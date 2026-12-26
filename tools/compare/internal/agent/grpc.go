package agent

import (
	"bytes"
	"context"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"math"
	"net"
	"slices"
	"strings"
	"time"

	// They register the messages that the recorded calls are decoded with.
	_ "github.com/Ptt-official-app/go-pttbbs/boardd"
	_ "github.com/Ptt-official-app/go-pttbbs/mand"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
	"google.golang.org/grpc"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/credentials/insecure"
	"google.golang.org/grpc/metadata"
	"google.golang.org/grpc/status"
	"google.golang.org/protobuf/encoding/protojson"
	"google.golang.org/protobuf/proto"
	"google.golang.org/protobuf/reflect/protoreflect"
	"google.golang.org/protobuf/reflect/protoregistry"
	"google.golang.org/protobuf/types/dynamicpb"
)

// rawCodec passes the messages on as they are.
type rawCodec struct{}

func (rawCodec) Name() string { return "proto" }

func (rawCodec) Marshal(message any) ([]byte, error) { return *message.(*[]byte), nil }

func (rawCodec) Unmarshal(data []byte, message any) error {
	*message.(*[]byte) = append([]byte(nil), data...)
	return nil
}

func (a *agent) serveGRPC(name, address string) error {
	upstream, err := grpc.NewClient("passthrough:///"+upstreamHost+address,
		grpc.WithTransportCredentials(insecure.NewCredentials()),
		grpc.WithDefaultCallOptions(grpc.ForceCodec(rawCodec{})))
	if err != nil {
		return err
	}
	// Every method of the two services takes one message and returns one.
	forward := func(_ any, stream grpc.ServerStream) error {
		method, _ := grpc.MethodFromServerStream(stream)
		ctx := stream.Context()
		var request, response []byte
		if err := stream.RecvMsg(&request); err != nil {
			return err
		}
		record := &protocol.GRPCRecord{Server: name, Method: method}
		incoming, _ := metadata.FromIncomingContext(ctx)
		record.Metadata = incoming
		if deadline, ok := ctx.Deadline(); ok {
			record.TimeoutSeconds = int(math.Round(time.Until(deadline).Seconds()))
		}
		decode(record, a.tampers.text(protocol.TamperGRPC, request))
		var err error
		failure := a.failures.find(name, method, "", true)
		switch {
		case failure == nil:
			err = upstream.Invoke(forwarded(ctx, incoming), method, &request, &response)
		case failure.Kind == protocol.FailHang:
			select {
			case <-ctx.Done():
				err = status.FromContextError(ctx.Err()).Err()
			case <-time.After(patience):
				err = status.Error(codes.Unavailable, "the backend did not give up")
			}
		default:
			err = status.Error(codes.Code(failure.Status), failure.Body)
		}
		record.Code = status.Code(err).String()
		if failure != nil && failure.Kind == protocol.FailHang {
			// Whether the deadline or the end of the call comes first is up to chance.
			record.Code = "no answer"
		}
		a.recorder.add(protocol.Record{GRPC: record})
		if err != nil {
			return err
		}
		return stream.SendMsg(&response)
	}
	var running *grpc.Server
	return a.serveAs(name, &server{
		start: func() error {
			listener, err := net.Listen("tcp", address)
			if err != nil {
				return err
			}
			current := grpc.NewServer(grpc.ForceServerCodec(rawCodec{}), grpc.UnknownServiceHandler(forward))
			running = current
			go func() { logged(name, current.Serve(listener)) }()
			return nil
		},
		stop: func() { running.Stop() },
	})
}

func forwarded(ctx context.Context, incoming metadata.MD) context.Context {
	outgoing := metadata.MD{}
	for key, values := range incoming {
		if !strings.HasPrefix(key, ":") && key != "content-type" && key != "user-agent" {
			outgoing[key] = values
		}
	}
	return metadata.NewOutgoingContext(ctx, outgoing)
}

// decode keeps the bytes of what it cannot read, so that they are compared all the same.
func decode(record *protocol.GRPCRecord, message []byte) {
	record.Undecoded = message
	name := protoreflect.FullName(strings.ReplaceAll(strings.TrimPrefix(record.Method, "/"), "/", "."))
	descriptor, err := protoregistry.GlobalFiles.FindDescriptorByName(name)
	if err != nil {
		return
	}
	method, ok := descriptor.(protoreflect.MethodDescriptor)
	if !ok {
		return
	}
	decoded := dynamicpb.NewMessage(method.Input())
	if err := proto.Unmarshal(message, decoded); err != nil {
		return
	}
	text, err := protojson.MarshalOptions{UseProtoNames: true}.Marshal(decoded)
	if err != nil {
		return
	}
	// protojson puts spaces in at random.
	var compact bytes.Buffer
	if err := json.Compact(&compact, text); err != nil {
		return
	}
	record.Message, record.Undecoded = compact.Bytes(), nil
	record.Unknown = unknownFields("", decoded)
}

func unknownFields(path string, message protoreflect.Message) []string {
	var found []string
	if unknown := message.GetUnknown(); len(unknown) > 0 {
		found = append(found, path+"="+hex.EncodeToString(unknown))
	}
	message.Range(func(field protoreflect.FieldDescriptor, value protoreflect.Value) bool {
		below := path + "." + string(field.Name())
		switch {
		case field.Message() == nil || field.IsMap():
		case field.IsList():
			for i := range value.List().Len() {
				found = append(found, unknownFields(fmt.Sprintf("%s[%d]", below, i), value.List().Get(i).Message())...)
			}
		default:
			found = append(found, unknownFields(below, value.Message())...)
		}
		return true
	})
	slices.Sort(found)
	return found
}
