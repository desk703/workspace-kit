//! Built-in authoring guidance is independent of the current workspace.
use super::{Language, VERSION};
use serde_json::{Value, json};
use std::fmt::Write;

pub(super) struct Topic {
    id: &'static str,
    en: &'static str,
    zh: &'static str,
}

macro_rules! topic {
    ($id:literal) => {
        Topic {
            id: $id,
            en: include_str!(concat!("../guides/", $id, ".md")),
            zh: include_str!(concat!("../guides/", $id, ".zh-CN.md")),
        }
    };
}

const TOPICS: &[Topic] = &[
    topic!("workspace"),
    topic!("context"),
    topic!("domain"),
    topic!("skill"),
    topic!("tool"),
    topic!("task"),
    topic!("local"),
];

impl Topic {
    fn body(&self, lang: Language) -> &'static str {
        lang.text(self.en, self.zh)
    }

    fn title(&self, lang: Language) -> &'static str {
        self.body(lang)
            .lines()
            .next()
            .unwrap_or_default()
            .trim_start_matches("# ")
    }
}

pub(super) fn lookup(id: &str, lang: Language) -> Result<&'static Topic, String> {
    TOPICS.iter().find(|topic| topic.id == id).ok_or_else(|| {
        if lang.chinese() {
            format!("未知指引主题 {id:?}，用 wk guide 查看可用主题")
        } else {
            format!("unknown guide topic {id:?}. Run wk guide to list topics")
        }
    })
}

pub(super) fn render(topic: Option<&Topic>, lang: Language, json: bool) -> String {
    let envelope = |result: Value| {
        format!(
            "{}\n",
            json!({"schemaVersion":2, "version":VERSION, "result":result})
        )
    };
    if let Some(topic) = topic {
        let body = topic.body(lang);
        return if json {
            envelope(json!({"id":topic.id, "title":topic.title(lang), "body":body}))
        } else {
            body.into()
        };
    }
    let overview = lang.text(
        "Keep work in local files, organize knowledge by domain and leave tasks ready for handoff. Read only the topic you need. Adapt recommendations to the workspace. Use wk check for structural checks and confirm permission before acting.",
        "用本地文件保存工作，按领域组织知识，让任务可接续。按需阅读以下主题，结合工作区选用建议。用 wk check 检查结构，执行前另行核对授权。",
    );
    if json {
        let topics: Vec<_> = TOPICS
            .iter()
            .map(|t| json!({"id":t.id, "title":t.title(lang)}))
            .collect();
        return envelope(json!({"overview":overview, "topics":topics}));
    }
    let mut text = format!("{overview}\n\n");
    for t in TOPICS {
        writeln!(text, "wk guide {:<10}  {}", t.id, t.title(lang)).expect("writing to a string");
    }
    text
}
