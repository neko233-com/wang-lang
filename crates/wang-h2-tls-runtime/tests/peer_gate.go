// Independent Go standard-library TLS ALPN H2 peers; no external network or dep.
package main

import (
	"bufio"
	"bytes"
	"context"
	"crypto/tls"
	"crypto/x509"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

const total = 262144
const chunk = 16384

var certRoot = "/cert"

func certFile(name string) string { return filepath.Join(certRoot, name) }

func fill(at int, b []byte) {
	for i := range b {
		b[i] = byte((at + i) % 251)
	}
}
func verify(r io.Reader) error {
	var b [chunk]byte
	at := 0
	for {
		n, e := r.Read(b[:])
		for i, x := range b[:n] {
			if x != byte((at+i)%251) {
				return fmt.Errorf("byte mismatch %d", at+i)
			}
		}
		at += n
		if e != nil {
			if e == io.EOF && at == total {
				return nil
			}
			return fmt.Errorf("read %d: %v", at, e)
		}
		if at > total {
			return errors.New("oversized body")
		}
	}
}

type patternReader struct{ at int }

func (r *patternReader) Read(b []byte) (int, error) {
	if r.at == total {
		return 0, io.EOF
	}
	n := min(len(b), total-r.at)
	fill(r.at, b[:n])
	r.at += n
	return n, nil
}
func request(client *http.Client, address, path, method string, body io.Reader) (*http.Response, error) {
	r, e := http.NewRequest(method, "https://"+address+path, body)
	if e != nil {
		return nil, e
	}
	if method == "POST" {
		r.ContentLength = total
	}
	resp, e := client.Do(r)
	if e != nil {
		return nil, e
	}
	if resp.StatusCode != 200 || resp.ProtoMajor != 2 || resp.TLS == nil || resp.TLS.NegotiatedProtocol != "h2" || resp.TLS.Version != tls.VersionTLS13 {
		resp.Body.Close()
		return nil, fmt.Errorf("bad response status=%d proto=%s", resp.StatusCode, resp.Proto)
	}
	return resp, nil
}
func exact(client *http.Client, address, path, want string) error {
	resp, e := request(client, address, path, "GET", nil)
	if e != nil {
		return e
	}
	defer resp.Body.Close()
	b, e := io.ReadAll(io.LimitReader(resp.Body, 32))
	if e != nil || !bytes.Equal(b, []byte(want)) {
		return fmt.Errorf("response %q %v", b, e)
	}
	return nil
}
func serverProof(peer string) error {
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, peer, "server", certFile("server.der"), certFile("server-key.der"))
	out, e := cmd.StdoutPipe()
	if e != nil {
		return e
	}
	cmd.Stderr = os.Stderr
	if e = cmd.Start(); e != nil {
		return e
	}
	defer func() { _ = cmd.Process.Kill(); _ = cmd.Wait() }()
	lines := make(chan string, 8)
	go func() {
		scanner := bufio.NewScanner(out)
		for scanner.Scan() {
			lines <- scanner.Text()
		}
		close(lines)
	}()
	var line string
	select {
	case line = <-lines:
	case <-time.After(3 * time.Second):
		return errors.New("ready timeout")
	}
	if !strings.HasPrefix(line, "ready 127.0.0.1:") {
		return fmt.Errorf("ready %s", line)
	}
	address := strings.TrimPrefix(line, "ready ")
	p := &http.Protocols{}
	p.SetHTTP2(true)
	var dials atomic.Int64
	roots := x509.NewCertPool()
	caDER, e := os.ReadFile(certFile("ca.der"))
	if e != nil {
		return e
	}
	ca, e := x509.ParseCertificate(caDER)
	if e != nil {
		return e
	}
	roots.AddCert(ca)
	tr := &http.Transport{Protocols: p, TLSClientConfig: &tls.Config{RootCAs: roots, ServerName: "localhost", MinVersion: tls.VersionTLS13}, MaxConnsPerHost: 1, MaxIdleConnsPerHost: 1, DialContext: func(ctx context.Context, network, addr string) (net.Conn, error) {
		dials.Add(1)
		return (&net.Dialer{Timeout: 2 * time.Second}).DialContext(ctx, network, addr)
	}}
	defer tr.CloseIdleConnections()
	cl := &http.Client{Transport: tr, Timeout: 8 * time.Second}
	held := make(chan error, 1)
	go func() {
		resp, e := request(cl, address, "/hold", "POST", &patternReader{})
		if e != nil {
			held <- e
			return
		}
		defer resp.Body.Close()
		if e = verify(resp.Body); e == nil && resp.Trailer.Get("X-Wang-Proof") != "complete" {
			e = errors.New("missing response trailer")
		}
		held <- e
	}()
	select {
	case line = <-lines:
	case <-time.After(3 * time.Second):
		return errors.New("held window not observed")
	}
	if line != "held" {
		return fmt.Errorf("expected held window, got %s", line)
	}
	// Real Go TLS ALPN H2 client completes another stream on same connection
	// while the first stream's initial bounded connection credit remains held.
	start := time.Now()
	if e = exact(cl, address, "/fast", "fast"); e != nil {
		return e
	}
	if time.Since(start) > 2*time.Second {
		return errors.New("fast stream delayed")
	}
	select {
	case e = <-held:
		if e != nil {
			return e
		}
	case <-time.After(6 * time.Second):
		return errors.New("held stream timeout")
	}
	_, e = request(cl, address, "/reset", "GET", nil)
	if e == nil {
		return errors.New("RST_STREAM ignored")
	}
	if e = exact(cl, address, "/fast", "fast"); e != nil {
		return e
	}
	if e = exact(cl, address, "/shutdown", "bye"); e != nil {
		return e
	}
	if dials.Load() != 1 {
		return fmt.Errorf("expected one multiplex TCP link, got %d", dials.Load())
	}
	tr.CloseIdleConnections()
	if e = cmd.Wait(); e != nil {
		return fmt.Errorf("server proof %v", e)
	}
	for line = range lines {
		fmt.Println(line)
	}
	fmt.Println("Independent Go TLS ALPN H2 client: one TCP connection, concurrent held+fast streams, exact 256KiB each way, trailers, reset isolation, graceful GOAWAY")
	return nil
}
func clientProof(peer string) error {
	ln, e := net.Listen("tcp4", "127.0.0.1:0")
	if e != nil {
		return e
	}
	defer ln.Close()
	p := &http.Protocols{}
	p.SetHTTP2(true)
	var mu sync.Mutex
	remotes := map[string]struct{}{}
	echo, fast := 0, 0
	var bad error
	s := &http.Server{Protocols: p, ReadHeaderTimeout: 3 * time.Second, Handler: http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		mu.Lock()
		remotes[r.RemoteAddr] = struct{}{}
		if r.ProtoMajor != 2 || r.TLS == nil || r.TLS.NegotiatedProtocol != "h2" || r.TLS.Version != tls.VersionTLS13 {
			bad = errors.New("not TLS ALPN H2")
		}
		mu.Unlock()
		switch r.URL.Path {
		case "/fast":
			mu.Lock()
			fast++
			mu.Unlock()
			_, _ = io.WriteString(w, "fast")
		case "/echo":
			if e := verify(r.Body); e != nil {
				mu.Lock()
				bad = e
				mu.Unlock()
				http.Error(w, "bad", 400)
				return
			}
			mu.Lock()
			echo++
			mu.Unlock()
			w.Header().Set("Trailer", "X-Wang-Proof")
			var data [chunk]byte
			for at := 0; at < total; at += len(data) {
				fill(at, data[:])
				if _, e = w.Write(data[:]); e != nil {
					mu.Lock()
					bad = e
					mu.Unlock()
					return
				}
			}
			w.Header().Set("X-Wang-Proof", "complete")
		default:
			http.Error(w, "unexpected", 404)
		}
	})}
	go func() { _ = s.ServeTLS(ln, certFile("server.pem"), certFile("server.key")) }()
	defer s.Close()
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, peer, "client", ln.Addr().String(), certFile("ca.der"), "localhost")
	cmd.Stdout = os.Stdout
	cmd.Stderr = os.Stderr
	if e = cmd.Run(); e != nil {
		return e
	}
	mu.Lock()
	defer mu.Unlock()
	if bad != nil {
		return bad
	}
	if echo != 1 || fast != 1 || len(remotes) != 1 {
		return fmt.Errorf("origin echo/fast/connection %d/%d/%d", echo, fast, len(remotes))
	}
	fmt.Println("Independent Go TLS ALPN H2 origin: client adapter multiplexed two streams on same TCP, exact 256KiB each way and trailers")
	return nil
}
func negativeClient(peer string, protocols []string, ca, name string) error {
	cert, e := tls.LoadX509KeyPair(certFile("server.pem"), certFile("server.key"))
	if e != nil {
		return e
	}
	ln, e := net.Listen("tcp4", "127.0.0.1:0")
	if e != nil {
		return e
	}
	defer ln.Close()
	result := make(chan error, 1)
	go func() {
		raw, e := ln.Accept()
		if e != nil {
			result <- e
			return
		}
		defer raw.Close()
		raw.SetDeadline(time.Now().Add(4 * time.Second))
		conn := tls.Server(raw, &tls.Config{Certificates: []tls.Certificate{cert}, NextProtos: protocols, MinVersion: tls.VersionTLS13})
		if e = conn.Handshake(); e == nil {
			var window [32]byte
			n, _ := conn.Read(window[:])
			if n != 0 {
				result <- fmt.Errorf("negative received app bytes %d", n)
				return
			}
		}
		result <- nil
	}()
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, peer, "client", ln.Addr().String(), ca, name)
	cmd.Stdout = io.Discard
	cmd.Stderr = io.Discard
	if e = cmd.Run(); e == nil || ctx.Err() != nil {
		return fmt.Errorf("negative accepted or timed out: %v", e)
	}
	select {
	case e = <-result:
		return e
	case <-ctx.Done():
		return ctx.Err()
	}
}

func main() {
	if len(os.Args) != 2 && len(os.Args) != 3 {
		fmt.Fprintln(os.Stderr, "usage: peer_gate path/to/peer [absolute-cert-root]")
		os.Exit(2)
	}
	if len(os.Args) == 3 {
		certRoot = os.Args[2]
		if !filepath.IsAbs(certRoot) {
			fmt.Fprintln(os.Stderr, "certificate root must be absolute")
			os.Exit(2)
		}
	}
	if e := serverProof(os.Args[1]); e != nil {
		fmt.Fprintln(os.Stderr, e)
		os.Exit(1)
	}
	if e := clientProof(os.Args[1]); e != nil {
		fmt.Fprintln(os.Stderr, e)
		os.Exit(1)
	}
	for _, c := range []struct {
		protocols []string
		ca, name  string
	}{
		{[]string{"h2"}, certFile("untrusted.der"), "localhost"},
		{[]string{"h2"}, certFile("ca.der"), "wrong.invalid"},
		{[]string{"http/1.1"}, certFile("ca.der"), "localhost"},
		{nil, certFile("ca.der"), "localhost"},
	} {
		if e := negativeClient(os.Args[1], c.protocols, c.ca, c.name); e != nil {
			fmt.Fprintln(os.Stderr, e)
			os.Exit(1)
		}
	}
	fmt.Println("TLS ALPN H2 negative client: wrong CA/name/HTTP1 ALPN/missing ALPN rejected with zero application bytes")
}
