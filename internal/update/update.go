// Package update handles explicit requests for official Workspace Kit releases.
package update

import (
	"context"
	"crypto/ed25519"
	"crypto/sha256"
	"crypto/x509"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"go/version"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"runtime"
	"strings"
	"time"

	"github.com/desk703/workspace-kit/internal/i18n"
)

const repo = "desk703/workspace-kit"
const latestURL = "https://api.github.com/repos/" + repo + "/releases/latest"

var stable = regexp.MustCompile(`^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$`)

type Result struct {
	Current   string `json:"current"`
	Latest    string `json:"latest,omitempty"`
	Available bool   `json:"available"`
	Major     bool   `json:"major"`
	Updated   bool   `json:"updated"`
}

func Run(current, publicKey string, check, major bool) (Result, error) {
	client := &http.Client{Timeout: 60 * time.Second}
	return run(client, current, publicKey, check, major, os.Executable)
}

func run(client *http.Client, current, publicKey string, check, major bool, executable func() (string, error)) (Result, error) {
	r := Result{Current: current}
	if !stable.MatchString(current) {
		if check && current == "dev" {
			return r, nil
		}
		return r, i18n.Errorf("install an official release first", "请先安装正式发行版")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	data, err := get(ctx, client, latestURL, 1<<20)
	if err != nil {
		return r, err
	}
	if data == nil { // No published releases.
		return r, nil
	}
	var release struct {
		Tag               string `json:"tag_name"`
		Draft, Prerelease bool
	}
	if err = json.Unmarshal(data, &release); err != nil {
		return r, err
	}
	next, ok := strings.CutPrefix(release.Tag, "v")
	if !ok || release.Draft || release.Prerelease || !stable.MatchString(next) {
		return r, i18n.Errorf("invalid stable release", "稳定版信息无效")
	}
	r.Latest = next
	// go/version compares the three validated numeric components without overflow.
	if version.Compare("go"+next, "go"+current) <= 0 {
		return r, nil
	}
	r.Available = true
	a, _, _ := strings.Cut(current, ".")
	b, _, _ := strings.Cut(next, ".")
	r.Major = a != b
	if check {
		return r, nil
	}
	if r.Major && !major {
		return r, i18n.Errorf("review v%s before running wk update --major", "请先查看 v%s 的变更，再决定是否运行 wk update --major", next)
	}
	path, err := executable()
	if err != nil {
		return r, err
	}
	path, err = filepath.EvalSymlinks(path)
	if err != nil {
		return r, err
	}
	original, err := os.Stat(path)
	if err != nil {
		return r, err
	}
	binary, err := download(client, release.Tag, publicKey)
	if err != nil {
		return r, err
	}
	if err = replace(path, original, binary, current, next); err != nil {
		return r, err
	}
	r.Updated = true
	return r, nil
}

func get(ctx context.Context, client *http.Client, url string, limit int64) ([]byte, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, url, nil)
	if err != nil {
		return nil, err
	}
	resp, err := client.Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode == http.StatusNotFound && url == latestURL {
		return nil, nil
	}
	if resp.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("GitHub: HTTP %d", resp.StatusCode)
	}
	return readLimited(resp.Body, limit)
}

func readLimited(reader io.Reader, limit int64) ([]byte, error) {
	data, err := io.ReadAll(io.LimitReader(reader, limit+1))
	if int64(len(data)) > limit {
		return nil, i18n.Errorf("release file too large", "发行文件过大")
	}
	return data, err
}

func download(client *http.Client, tag, key string) ([]byte, error) {
	der, err := base64.StdEncoding.DecodeString(key)
	if err != nil {
		return nil, err
	}
	pub, err := x509.ParsePKIXPublicKey(der)
	k, ok := pub.(ed25519.PublicKey)
	if err != nil || !ok {
		return nil, i18n.Errorf("missing or invalid release key", "缺少有效的发行公钥")
	}
	base := "https://github.com/" + repo + "/releases/download/" + tag + "/"
	ctx, cancel := context.WithTimeout(context.Background(), time.Minute)
	defer cancel()
	sums, err := get(ctx, client, base+"SHA256SUMS", 4096)
	if err != nil {
		return nil, err
	}
	sig, err := get(ctx, client, base+"SHA256SUMS.sig", ed25519.SignatureSize)
	if err != nil {
		return nil, err
	}
	if !ed25519.Verify(k, sums, sig) {
		return nil, i18n.Errorf("invalid release signature", "发行签名无效")
	}
	windows := runtime.GOOS == "windows"
	name := "wk-" + tag + "-" + runtime.GOOS + "-" + runtime.GOARCH
	if windows {
		name += ".zip"
	} else {
		name += ".tar.gz"
	}
	archive, err := get(ctx, client, base+name, 32<<20)
	if err != nil {
		return nil, err
	}
	expected := fmt.Sprintf("%x  %s", sha256.Sum256(archive), name)
	for line := range strings.SplitSeq(string(sums), "\n") {
		if line == expected {
			return unpack(archive, windows)
		}
	}
	return nil, i18n.Errorf("checksum mismatch for %s", "%s 校验失败", name)
}
