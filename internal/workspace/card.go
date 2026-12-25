package workspace

import (
	"fmt"
	"strings"
	"unicode/utf8"
)

// Only flush-left fields and headings can define work facts. Keep the source
// bytes intact until after deciding whether this line belongs to an example.
type cardBlocks struct {
	fence   string
	comment bool
}
type lineKind int

const (
	plain lineKind = iota
	indented
	fenced
	hint
	comment
	mixed
)

func (b *cardBlocks) classify(line string) lineKind {
	s := strings.TrimSpace(line)
	indent := line[:len(line)-len(strings.TrimLeft(line, " \t"))]
	code := len(indent) >= 4 || strings.ContainsRune(indent, '\t')
	if b.fence != "" {
		if !code && strings.HasPrefix(s, b.fence) && strings.Trim(s, b.fence[:1]) == "" {
			b.fence = ""
		}
		return fenced
	}
	if b.comment {
		if _, tail, closed := strings.Cut(s, "-->"); closed {
			b.comment = strings.LastIndex(s, "<!--") > strings.LastIndex(s, "-->")
			if tail != "" {
				return mixed
			}
		}
		return comment
	}
	if s == "" {
		return plain
	}
	if code {
		return indented
	}
	if strings.HasPrefix(s, "```") || strings.HasPrefix(s, "~~~") {
		b.fence = s[:len(s)-len(strings.TrimLeft(s, s[:1]))]
		return fenced
	}
	if before, rest, ok := strings.Cut(s, "<!--"); ok {
		content, tail, closed := strings.Cut(rest, "-->")
		b.comment = !closed || strings.LastIndex(s, "<!--") > strings.LastIndex(s, "-->")
		if before == "" && tail == "" && !strings.Contains(content, "--") && !strings.HasPrefix(content, ">") && !strings.HasPrefix(content, "->") {
			if closed {
				return hint
			}
			return comment
		}
		return mixed
	}
	if strings.Contains(s, "-->") {
		return mixed
	}
	if indent != "" {
		return indented
	}
	return plain
}

func heading(line string) (string, bool) {
	if !strings.HasPrefix(line, "## ") && !strings.HasPrefix(line, "##\t") {
		return "", false
	}
	title := strings.TrimSpace(line[3:])
	if prefix := strings.TrimRight(title, "#"); strings.HasSuffix(prefix, " ") || strings.HasSuffix(prefix, "\t") {
		title = strings.TrimSpace(prefix)
	}
	return title, true
}

// Hints are optional. Ignore lines with inline examples rather than guessing
// which of their links describe real materials.
func linkCandidate(line string) bool {
	return strings.Contains(line, "](") && !strings.Contains(line, "`") && !strings.HasPrefix(line, ">")
}

type fieldSpan struct {
	key           string
	start, end    int
	chineseStatus bool
}
type cardHeader struct {
	title  string
	values map[string]string
	spans  []fieldSpan
	end    int
}

// Parsing and editing use the same byte ranges, including on BOM/CRLF cards.
func readHeader(body string) (cardHeader, error) {
	h := cardHeader{values: map[string]string{}}
	var blocks cardBlocks
	for raw := range strings.Lines(body) {
		line := strings.TrimSuffix(strings.TrimSuffix(raw, "\n"), "\r")
		if h.end == 0 {
			line = strings.TrimPrefix(line, "\uFEFF")
		}
		_, section := heading(line)
		if section && !blocks.comment {
			break
		}
		kind := blocks.classify(line)
		if kind == fenced {
			break
		}
		h.end += len(raw)
		if h.end > 64<<10 {
			return h, fmt.Errorf("card header exceeds 64 KiB")
		}
		if !utf8.ValidString(line) {
			return h, fmt.Errorf("invalid UTF-8")
		}
		switch kind {
		case comment, hint:
			continue
		case mixed:
			return h, fmt.Errorf("ambiguous comment in task header")
		case indented:
			if key, _ := field(strings.TrimSpace(line)); key != "" {
				return h, fmt.Errorf("ambiguous indented field %q in task header", key)
			}
			continue
		}
		if h.title == "" && strings.HasPrefix(line, "# ") {
			h.title = brief(line[2:])
		}
		key, value := field(line)
		if key == "" {
			continue
		}
		if _, ok := h.values[key]; ok {
			return h, fmt.Errorf("duplicate field %s", key)
		}
		h.values[key] = strings.TrimSpace(value)
		end := h.end - len(raw) + len(strings.TrimRight(raw, "\r\n"))
		h.spans = append(h.spans, fieldSpan{key, end - len(value), end, key == "status" && strings.Contains(line, "当前状态")})
	}
	if blocks.comment {
		return h, fmt.Errorf("unclosed comment in task header")
	}
	return h, nil
}
