package runner

import (
	"fmt"
	"slices"
	"strings"

	"github.com/Ptt-official-app/pttbbs-backend-rs/tools/compare/internal/env"
)

// Endpoint is a route, or one of the endpoints of the OpenID provider, which share a route.
type Endpoint struct {
	env.Route
	// Body tells two endpoints with the same path apart. A request belongs to the first one whose
	// Body it contains.
	Body string
}

func (e Endpoint) String() string {
	if e.Body == "" {
		return e.Path
	}
	return e.Path + " with " + e.Body
}

// anyMethod is for an endpoint of the provider, which does not register its methods.
const anyMethod = "ANY"

// oidcRoute hands everything below it to the provider.
const oidcRoute = "/api/oidc/*path"

// oidcEndpoints are those of the provider. It also announces an endpoint for introspection and one
// for devices, but at paths outside of the route, where a client gets the start page.
var oidcEndpoints = []Endpoint{
	{Route: env.Route{Method: anyMethod, Path: "/api/oidc/auth"}},
	{Route: env.Route{Method: anyMethod, Path: "/api/oidc/auth/callback"}},
	{Route: env.Route{Method: anyMethod, Path: "/api/oidc/token"}, Body: "grant_type=refresh_token"},
	{Route: env.Route{Method: anyMethod, Path: "/api/oidc/token"}},
	{Route: env.Route{Method: anyMethod, Path: "/api/oidc/user"}},
	{Route: env.Route{Method: anyMethod, Path: "/api/oidc/revoke"}},
	{Route: env.Route{Method: anyMethod, Path: "/api/oidc/end_session"}},
	{Route: env.Route{Method: anyMethod, Path: "/api/oidc/keys"}},
	{Route: env.Route{Method: anyMethod, Path: "/oauth/introspect"}},
	{Route: env.Route{Method: anyMethod, Path: "/device_authorization"}},
}

// Coverage has the endpoints that lack a kind of case. Without a case at all they lack both.
type Coverage struct {
	All            []Endpoint
	WithoutSuccess []Endpoint
	WithoutFailure []Endpoint
}

// Cover looks at the cases of the modes in which the backend has this setting of IS_ALL_GUEST.
func Cover(routes []env.Route, cases []*Case, allGuest bool) Coverage {
	coverage := Coverage{All: endpointsOf(routes)}
	succeeds, fails := map[Endpoint]bool{}, map[Endpoint]bool{}
	for _, c := range cases {
		if !slices.ContainsFunc(c.Modes, func(mode env.Mode) bool { return mode.AllGuest() == allGuest }) {
			continue
		}
		for _, step := range c.Steps {
			endpoint, ok := endpointOf(coverage.All, step)
			switch {
			case !ok:
			case step.Empty && *step.Status < 400:
				// An empty list does not show that the endpoint finds anything.
			case *step.Status < 400:
				succeeds[endpoint] = true
			default:
				fails[endpoint] = true
			}
		}
	}
	for _, endpoint := range coverage.All {
		if !succeeds[endpoint] {
			coverage.WithoutSuccess = append(coverage.WithoutSuccess, endpoint)
		}
		if !fails[endpoint] {
			coverage.WithoutFailure = append(coverage.WithoutFailure, endpoint)
		}
	}
	return coverage
}

// Uncovered says why some endpoints lack a kind of case.
type Uncovered struct {
	Missing string `json:"missing"`
	// Endpoints are written as in the output of routes: the method, a space and the path.
	Endpoints []string `json:"endpoints"`
	Reason    string   `json:"reason"`

	used map[string]bool
}

const (
	missingSuccess = "success"
	missingFailure = "failure"
)

func LoadUncovered(filename string) ([]*Uncovered, error) {
	var entries []*Uncovered
	if err := loadJSON(filename, &entries); err != nil {
		return nil, err
	}
	for _, entry := range entries {
		if entry.Missing != missingSuccess && entry.Missing != missingFailure || len(entry.Endpoints) == 0 || entry.Reason == "" {
			return nil, fmt.Errorf("%s: an entry needs success or failure, endpoints and a reason", filename)
		}
		entry.used = map[string]bool{}
	}
	return entries, nil
}

// Unexplained returns the endpoints that lack a kind of case for no reason.
func (c Coverage) Unexplained(entries []*Uncovered) (withoutSuccess, withoutFailure []Endpoint) {
	return unexplained(c.WithoutSuccess, missingSuccess, entries), unexplained(c.WithoutFailure, missingFailure, entries)
}

func unexplained(endpoints []Endpoint, missing string, entries []*Uncovered) []Endpoint {
	var left []Endpoint
	for _, endpoint := range endpoints {
		name := endpoint.Method + " " + endpoint.String()
		explained := false
		for _, entry := range entries {
			if entry.Missing == missing && slices.Contains(entry.Endpoints, name) {
				entry.used[name], explained = true, true
			}
		}
		if !explained {
			left = append(left, endpoint)
		}
	}
	return left
}

// Outdated returns the endpoints of the entry that have a case by now, or that do not exist.
func (u *Uncovered) Outdated() []string {
	return slices.DeleteFunc(slices.Clone(u.Endpoints), func(name string) bool { return u.used[name] })
}

func endpointsOf(routes []env.Route) []Endpoint {
	var endpoints []Endpoint
	hasProvider := false
	for _, route := range routes {
		if route.Path == oidcRoute {
			hasProvider = true
			continue
		}
		endpoints = append(endpoints, Endpoint{Route: route})
	}
	if hasProvider {
		endpoints = append(endpoints, oidcEndpoints...)
	}
	return endpoints
}

// endpointOf picks the route like gin does: at the first segment where two routes differ, a name
// wins over a parameter, and a parameter over the rest of the path.
func endpointOf(endpoints []Endpoint, step *Step) (Endpoint, bool) {
	path, _, _ := strings.Cut(step.Path, "?")
	best, bestRank := Endpoint{}, ""
	for _, endpoint := range endpoints {
		if endpoint.Method != step.Method && endpoint.Method != anyMethod || !strings.Contains(step.Body, endpoint.Body) {
			continue
		}
		if rank, ok := match(endpoint.Path, path); ok && rank > bestRank {
			best, bestRank = endpoint, rank
		}
	}
	return best, bestRank != ""
}

// match returns a digit for each segment, higher for a closer match.
func match(pattern, path string) (string, bool) {
	patterns, segments := strings.Split(pattern, "/")[1:], strings.Split(path, "/")[1:]
	rank := ""
	for i, part := range patterns {
		if strings.HasPrefix(part, "*") {
			return rank + "1", i < len(segments)
		}
		if i >= len(segments) {
			return "", false
		}
		switch {
		case part == segments[i]:
			rank += "3"
		case strings.HasPrefix(part, ":") && segments[i] != "":
			rank += "2"
		default:
			return "", false
		}
	}
	return rank, len(patterns) == len(segments)
}
