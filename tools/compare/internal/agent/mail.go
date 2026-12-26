package agent

import (
	"bufio"
	"bytes"
	"errors"
	"fmt"
	"io"
	"net"
	"strings"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/protocol"
)

// mailServer accepts every mail. It speaks just enough SMTP for a client that sends one, and keeps
// the mail as it came over the wire.
func (a *agent) mailServer(address string) *server {
	var listener net.Listener
	return &server{
		start: func() (err error) {
			if listener, err = net.Listen("tcp", address); err == nil {
				go a.acceptMail(listener)
			}
			return err
		},
		stop: func() { logged("mail", listener.Close()) },
	}
}

func (a *agent) acceptMail(listener net.Listener) {
	for {
		connection, err := listener.Accept()
		if err != nil {
			if !errors.Is(err, net.ErrClosed) {
				logged("mail", err)
			}
			return
		}
		go func() {
			defer connection.Close()
			logged("mail", a.receiveMail(connection))
		}()
	}
}

func (a *agent) receiveMail(connection io.ReadWriter) error {
	reader := bufio.NewReader(connection)
	reply := func(line string) error {
		_, err := io.WriteString(connection, line+"\r\n")
		return err
	}
	if err := reply("220 mail ESMTP"); err != nil {
		return err
	}
	mail := &protocol.Mail{}
	for {
		line, err := reader.ReadString('\n')
		if err == io.EOF {
			return nil
		}
		if err != nil {
			return err
		}
		line = strings.TrimRight(line, "\r\n")
		verb, argument, _ := strings.Cut(line, " ")
		if failure := a.failures.find("mail", strings.ToUpper(verb), "", false); failure != nil {
			if failure.Kind == protocol.FailClose {
				return nil
			}
			if err := reply(fmt.Sprintf("%d %s", failure.Status, failure.Body)); err != nil {
				return err
			}
			continue
		}
		answer := "250 2.0.0 Ok"
		switch strings.ToUpper(verb) {
		case "EHLO":
			mail.Hello = line
			answer = "250-mail\r\n250-8BITMIME\r\n250 SMTPUTF8"
		case "HELO":
			mail.Hello = line
			answer = "250 mail"
		case "MAIL":
			mail.From = argument
		case "RCPT":
			mail.To = append(mail.To, argument)
		case "DATA":
			if err := reply("354 End data with <CR><LF>.<CR><LF>"); err != nil {
				return err
			}
			data, err := readData(reader)
			if err != nil {
				return err
			}
			mail.Data = a.tampers.text(protocol.TamperMail, data)
			a.recorder.add(protocol.Record{Mail: mail})
			mail = &protocol.Mail{Hello: mail.Hello}
			answer = "250 2.0.0 Ok: queued"
		case "RSET":
			mail = &protocol.Mail{Hello: mail.Hello}
		case "NOOP":
		case "QUIT":
			return reply("221 2.0.0 Bye")
		default:
			answer = fmt.Sprintf("502 5.5.2 %s not recognized", verb)
		}
		if err := reply(answer); err != nil {
			return err
		}
	}
}

func readData(reader *bufio.Reader) ([]byte, error) {
	var data bytes.Buffer
	for {
		line, err := reader.ReadBytes('\n')
		if err != nil {
			return nil, err
		}
		if string(line) == ".\r\n" {
			return data.Bytes(), nil
		}
		data.Write(bytes.TrimPrefix(line, []byte(".")))
	}
}
