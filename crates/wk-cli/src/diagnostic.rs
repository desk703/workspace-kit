//! Render structured Core failures only at the CLI boundary.
use crate::{Command, Language, Options};
use kit_core::{ConfigIssue, Error, ReferenceIssue};
use std::io;

impl Options {
    /// Only include an ID passed by the caller or resolved by a successful
    /// current-task lookup. Never re-open the workspace to format a failure.
    pub(super) fn diagnostic(&self, error: &Error) -> String {
        let zh = self.lang.chinese();
        let id = self.id.as_deref().filter(|s| !s.is_empty());
        if self.command == Command::Check
            && zh
            && let Error::At { path, source } = error
            && let Error::Config(ConfigIssue::Syntax(detail)) = source.as_ref()
        {
            return format!("{path}：{detail}");
        }
        if let Error::Registration(kit_core::RegistrationIssue::Unavailable(reason, path)) = error {
            return crate::query::repo_reason(self.lang, Some(reason), path);
        }
        match (error, id) {
            (Error::InvalidId, Some(id)) if self.command != Command::Templates => {
                if zh {
                    format!("任务 ID 无效，{id:?}")
                } else {
                    format!("invalid task ID {id:?}")
                }
            }
            (Error::Occupied(_), Some(id)) if self.command == Command::New => {
                if zh {
                    format!("任务 ID 已被占用，{id}")
                } else {
                    format!("task ID occupied: {id}")
                }
            }
            (Error::Busy(lock), _) if *lock == ".wk-write.lock" => {
                if zh {
                    format!("工作区锁 {lock} 已存在，请检查是否有其他进程正在写入")
                } else {
                    format!("openat {lock}: file exists")
                }
            }
            (Error::Busy(lock), Some(id)) if self.command == Command::Update => {
                if zh {
                    format!("任务锁 task/{id}/{lock} 已存在，请检查是否有其他进程正在写入")
                } else {
                    format!(
                        "cannot lock task (check for an active writer): openat task/{id}/{lock}: file exists"
                    )
                }
            }
            (Error::Io(e), _)
                if e.kind() == io::ErrorKind::CrossesDevices
                    && matches!(self.command, Command::Archive | Command::Restore) =>
            {
                self.lang
                    .text(
                        "cannot move a task across filesystems. The source remains in place",
                        "不能跨文件系统移动任务，源目录已保留",
                    )
                    .into()
            }
            _ => self.lang.error(error),
        }
    }
}

impl Language {
    pub(super) fn error(self, error: &Error) -> String {
        if !self.chinese() {
            return error.to_string();
        }
        match error {
            Error::Outside => "当前目录不属于工作区。可用 wk workspace init 初始化",
            Error::Registration(issue) => {
                use kit_core::RegistrationIssue::*;
                return match issue {
                    InvalidKey => "登记名称无效".into(),
                    Duplicate(name) => format!("登记名称 {name:?} 已存在"),
                    MissingLink(name) => format!("未知工作区关联 {name:?}"),
                    LocalLink => "请先移除对应的本机关联映射".into(),
                    InUse { name, path } => {
                        format!("仓库 {name:?} 仍被 {path} 引用，请先解除该引用")
                    }
                    Incomplete(area) => format!(
                        "无法完整核对{}引用，已停止撤销登记",
                        if *area == "task" { "任务" } else { "模板" }
                    ),
                    TaskRequired => "请用 --task 指定活动任务".into(),
                    NotAssociated { name, task } => format!("仓库 {name:?} 未关联任务 {task}"),
                    Unavailable(reason, path) => {
                        crate::query::repo_reason(self, Some(reason), path)
                    }
                    UnknownCheck(name) => format!("未声明检查项 {name:?}"),
                    ReadOnly => "无法替换只读配置 workspace-kit.json".into(),
                };
            }
            Error::InvalidConfig => "需要 schemaVersion 2、有效 id 和工作区名称",
            Error::AlreadyInitialized => "workspace-kit.json 已存在或无法访问",
            Error::InitChanged => "初始化期间工作区发生变化，请核实目录后再试",
            Error::InitCleanup { published: true } => {
                "工作区已初始化，未能释放 .wk-write.lock。请重新读取工作区并检查锁"
            }
            Error::InitCleanup { published: false } => {
                "初始化失败，未能释放 .wk-write.lock。请检查目录和锁后再试"
            }
            Error::Initialized(source) => {
                return format!("工作区已初始化，请重新读取工作区。{}", self.error(source));
            }
            Error::Config(issue) => match issue {
                ConfigIssue::NotFile => "需要普通文件",
                ConfigIssue::TooLarge => "文件超过 64 KiB",
                ConfigIssue::InvalidEncoding => "需要 UTF-8 编码的 JSON",
                ConfigIssue::Syntax(detail) => return format!("JSON 格式有误，{detail}"),
                ConfigIssue::TrailingData => "末尾包含多余数据",
                ConfigIssue::UnknownField(key) => return format!("未知配置字段 {key:?}"),
                ConfigIssue::Pattern => "exclude 需要合法的单个名称模式，不能含路径分隔符",
                ConfigIssue::Repository { key, id } => {
                    return format!("repositories 中的仓库 {key:?} 无效（{id}）");
                }
                ConfigIssue::Link(key) => return format!("links 中的工作区关联 {key:?} 无效"),
                ConfigIssue::Check(key) => return format!("checks 中的检查 {key:?} 无效"),
                ConfigIssue::LocalLink(key) => {
                    return format!("links 中的本机关联映射 {key:?} 无效");
                }
                ConfigIssue::LocalRepository(key) => {
                    return format!("repositories 中的本机仓库映射 {key:?} 无效");
                }
            },
            Error::InvalidCard => "任务卡需要标题、有效状态和类型",
            Error::Header(message) => message,
            Error::TooLarge | Error::InvalidEncoding => "文件需使用 UTF-8 编码且不超过 16 MiB",
            Error::NotDirectory => "需要真实目录，请勿使用链接或文件",
            Error::NotFile => "需要普通文件",
            Error::InvalidStatus(value) => return format!("无效的状态 {value:?}"),
            Error::UnknownRepository(key) => return format!("未知仓库 {key:?}"),
            Error::At { path, source } => {
                return match source.as_ref() {
                    Error::Io(e) if e.kind() == io::ErrorKind::NotFound => {
                        format!("文件或目录不存在：{path}")
                    }
                    Error::Io(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                        format!("没有访问权限：{path}")
                    }
                    // The v2 list exposes wrapped parser diagnostics verbatim.
                    Error::InvalidCard | Error::Header(_) => error.to_string(),
                    _ => format!("{path}：{}", self.error(source)),
                };
            }
            Error::InvalidId => "无效的 ID",
            Error::InvalidChange => "需要有效状态或单行修改",
            Error::Reference(issue) => {
                return match issue.as_ref() {
                    ReferenceIssue::Protected => self.error(&Error::Excluded),
                    ReferenceIssue::ProtectedDomain => "领域引用受工作区排除规则保护".into(),
                    ReferenceIssue::UnknownRepo(name) => format!("未知仓库 {name:?}"),
                    ReferenceIssue::Domain { domain, error } => {
                        format!("领域 {domain} 无效，{}", self.error(error))
                    }
                    ReferenceIssue::Cycle(id) => format!("父任务链在 {} 处循环", id.as_str()),
                    ReferenceIssue::Parent { id, error } => {
                        format!("父任务 {} 缺失或无效，{}", id.as_str(), self.error(error))
                    }
                };
            }
            Error::NoChanges => "请至少指定一项修改",
            Error::Template(issue) => {
                use kit_core::TemplateIssue::*;
                return match issue {
                    DirectoryId(id) => format!("模板目录 ID 无效，{id:?}"),
                    Link(path) => format!("模板路径含链接，{path}"),
                    Kind(kind) => format!("无效的模板 ID，{kind:?}"),
                    Unknown(kind) => format!("未知任务类型 {kind:?}，请运行 wk task templates"),
                    Mismatch(kind) => format!("模板类型须与目录 {kind:?} 相同"),
                    Planned(kind) => format!("模板 {kind:?} 的初始状态须为计划中"),
                    EntryLimit => "模板超过 512 项".into(),
                    Entry(path) => format!("不支持的模板条目 {path:?}"),
                    Size => "文件超过 64 KiB".into(),
                    Encoding => "文件须使用 UTF-8 编码".into(),
                    Total => "模板总大小超过 4 MiB".into(),
                    Directory(path) => format!("无效模板目录 {path:?}"),
                    ExpectedDirectory(path) => format!("任务目录位置不能写入普通文件，{path}"),
                    CheckoutFile(path) => format!("工作副本位置不能写入普通文件，{path}"),
                    Alias(path) => format!("模板输出名称存在别名冲突，{path}"),
                    Collision(path) => format!("文件和目录同名，{path}"),
                    CheckoutDirectory(path) => {
                        format!("工作副本目录 {path} 未声明，请检查任务副本字段")
                    }
                };
            }
            Error::Multiline(field) => return format!("{field} 必须为单行"),
            Error::Occupied(path) => return format!("目标已存在，{path}"),
            Error::CopiesInUse(id) => return format!("请先解除 {id} 的任务副本要求再移动"),
            Error::NestedCheckout => "请先移出工作副本或嵌套工作区再移动任务",
            Error::GitData(path) => {
                return format!("{path} 可能是 Git 管理目录，请先核实并移出关联工作树与 Git 数据");
            }
            Error::UnsafeMove => "任务含链接或特殊文件，无法安全移动",
            Error::StagingCleanup => "无法安全清理暂存目录，请核实工作区后再重试",
            Error::Excluded => "路径受工作区排除规则保护",
            Error::UnsafePath => "需要普通文件和真实目录，请勿使用链接",
            Error::Conflict => "任务版本已过期，请重新读取任务卡",
            Error::Busy(name) => return format!("无法锁定 {name}，请检查是否有其他进程正在写入"),
            Error::ReadOnly => "任务卡必须是可写的普通文件",
            Error::NoTask => "没有当前任务，请指定 ID",
            Error::Io(e) => return format!("文件操作失败，{e}"),
            Error::Cleanup(name) => return format!("未能释放 {name}，请核实任务卡和锁状态"),
        }
        .to_owned()
    }
}
