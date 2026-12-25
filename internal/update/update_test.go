package update

import (
	"archive/tar"
	"archive/zip"
	"bytes"
	"compress/gzip"
	"crypto/ed25519"
	"crypto/sha256"
	"crypto/x509"
	"encoding/base64"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
)

type transport func(*http.Request) (*http.Response, error)

func (f transport) RoundTrip(req *http.Request) (*http.Response, error) { return f(req) }

func fixtureClient(t *testing.T, files map[string][]byte) *http.Client {
	t.Helper()
	return &http.Client{Transport: transport(func(req *http.Request) (*http.Response, error) {
		data, ok := files[req.URL.String()]
		if !ok || req.Method != "GET" || req.Body != nil {
			t.Fatalf("unexpected request: %v", req)
		}
		status := 200
		if data == nil {
			status = 404
		}
		return &http.Response{StatusCode: status, Body: io.NopCloser(bytes.NewReader(data))}, nil
	})}
}

func TestReleasePolicy(t *testing.T) {
	for _, tc := range []struct {
		name, tag                     string
		check, available, major, fail bool
	}{
		{"newer", "v1.10.0", true, true, false, false},
		{"older", "v1.8.99", false, false, false, false},
		{"same", "v1.9.0", false, false, false, false},
		{"major notice", "v2.0.0", true, true, true, false},
		{"major blocked", "v2.0.0", false, true, true, true},
		{"preview", "v1.10.0-rc1", true, false, false, true},
		{"invalid", "v01.10.0", true, false, false, true},
		{"no prefix", "1.10.0", true, false, false, true},
		{"no release", "", true, false, false, false},
	} {
		t.Run(tc.name, func(t *testing.T) {
			var body []byte
			if tc.tag != "" {
				body = fmt.Appendf(nil, `{"tag_name":%q}`, tc.tag)
			}
			client := fixtureClient(t, map[string][]byte{latestURL: body})
			r, err := run(client, "1.9.0", "", tc.check, false, nil)
			if (err != nil) != tc.fail || r.Available != tc.available || r.Major != tc.major || r.Updated {
				t.Fatal(r, err)
			}
		})
	}
	for _, body := range []string{`{"tag_name":"v1.0.1","draft":true}`, `{"tag_name":"v1.0.1","prerelease":true}`, "malformed"} {
		if _, err := run(fixtureClient(t, map[string][]byte{latestURL: []byte(body)}), "1.0.0", "", true, false, nil); err == nil {
			t.Fatal(body)
		}
	}
	if _, err := run(fixtureClient(t, nil), "dev", "", true, false, nil); err != nil {
		t.Fatal(err)
	}
	if _, err := run(fixtureClient(t, nil), "dev", "", false, false, nil); err == nil {
		t.Fatal("dev install")
	}
}

func must(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}
func pack(t *testing.T, windows bool, data []byte, names ...string) []byte {
	t.Helper()
	var buf bytes.Buffer
	if windows {
		w := zip.NewWriter(&buf)
		for _, name := range names {
			f, err := w.Create(name)
			must(t, err)
			_, err = f.Write(data)
			must(t, err)
		}
		must(t, w.Close())
	} else {
		gz, err := gzip.NewWriterLevel(&buf, gzip.BestSpeed)
		must(t, err)
		w := tar.NewWriter(gz)
		for _, name := range names {
			must(t, w.WriteHeader(&tar.Header{Name: name, Size: int64(len(data)), Mode: 0755}))
			_, err = w.Write(data)
			must(t, err)
		}
		must(t, w.Close())
		must(t, gz.Close())
	}
	return buf.Bytes()
}

func TestArchive(t *testing.T) {
	for _, windows := range []bool{true, false} {
		name := "wk"
		if windows {
			name += ".exe"
		}
		content := []byte("fixture")
		got, err := unpack(pack(t, windows, content, name), windows)
		if err != nil || !bytes.Equal(got, content) {
			t.Fatal(err)
		}
		for _, names := range [][]string{{"../" + name}, {name, "extra"}, {"wrong"}} {
			if _, err := unpack(pack(t, windows, content, names...), windows); err == nil {
				t.Fatal(names)
			}
		}
	}
	if _, err := readLimited(strings.NewReader("abcd"), 3); err == nil {
		t.Fatal("oversize file")
	}
}

// Exercise the real wk version command before and after replacing a disposable copy.
func TestSignedInstall(t *testing.T) {
	dir := t.TempDir()
	windows := runtime.GOOS == "windows"
	exe, ext := "wk", ".tar.gz"
	if windows {
		exe, ext = "wk.exe", ".zip"
	}
	path := filepath.Join(dir, exe)
	pub, priv, err := ed25519.GenerateKey(nil)
	must(t, err)
	der, err := x509.MarshalPKIXPublicKey(pub)
	must(t, err)
	key := base64.StdEncoding.EncodeToString(der)
	build := func(file, v string) []byte {
		cmd := exec.Command("go", "build", "-ldflags=-s -w -X main.version="+v+" -X main.updatePublicKey="+key, "-o", file, "../../cmd/wk")
		if out, err := cmd.CombinedOutput(); err != nil {
			t.Fatalf("%s: %v", out, err)
		}
		data, err := os.ReadFile(file)
		must(t, err)
		return data
	}
	old := build(path, "1.0.0")
	next := build(filepath.Join(dir, "next.exe"), "1.1.0")
	bundle := pack(t, windows, next, exe)
	base := "https://github.com/desk703/workspace-kit/releases/download/v1.1.0/"
	name := "wk-v1.1.0-" + runtime.GOOS + "-" + runtime.GOARCH + ext
	sums := fmt.Appendf(nil, "%x  %s\n", sha256.Sum256(bundle), name)
	sig := ed25519.Sign(priv, sums)
	install := func(asset, manifest, signature []byte) (Result, error) {
		client := fixtureClient(t, map[string][]byte{
			latestURL:   []byte(`{"tag_name":"v1.1.0"}`),
			base + name: asset, base + "SHA256SUMS": manifest, base + "SHA256SUMS.sig": signature,
		})
		return run(client, "1.0.0", key, false, false, func() (string, error) { return path, nil })
	}
	for _, tc := range []struct {
		name                       string
		asset, manifest, signature []byte
	}{
		{"missing", nil, sums, sig},
		{"bad signature", bundle, sums, make([]byte, 64)},
		{"modified package", []byte("bad"), sums, sig},
		{"wrong platform", bundle, []byte("other"), ed25519.Sign(priv, []byte("other"))},
	} {
		t.Run(tc.name, func(t *testing.T) {
			if r, err := install(tc.asset, tc.manifest, tc.signature); err == nil || r.Updated {
				t.Fatal(r, err)
			}
			got, err := os.ReadFile(path)
			must(t, err)
			if !bytes.Equal(old, got) {
				t.Fatal("changed on failure")
			}
		})
	}
	info, err := os.Stat(path)
	must(t, err)
	if err = replace(path, info, old, "1.0.0", "1.1.0"); err == nil {
		t.Fatal("wrong version installed")
	}
	must(t, os.Mkdir(path+".update.lock", 0700))
	if err = replace(path, info, next, "1.0.0", "1.1.0"); err == nil {
		t.Fatal("ignored lock")
	}
	must(t, os.Remove(path+".update.lock"))
	must(t, verifyVersion(path, "1.0.0"))
	r, err := install(bundle, sums, sig)
	must(t, err)
	if !r.Updated || r.Latest != "1.1.0" {
		t.Fatal(r)
	}
	must(t, verifyVersion(path, "1.1.0"))
}
