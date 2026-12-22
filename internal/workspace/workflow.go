package workspace

import "fmt"

const Version = "1.1.0"

const Startup = "按本仓规则工作。续做用 wk task prime <id>，查历史用 wk task list，专业入口见 wk inspect 和 wk skill list。建卡、交接和评审前按需读 wk workflow。"

var topics = map[string]string{
	"": Startup + `
1. 核对范围和本仓 AGENTS.md。任务不明确时按标题或 ID 查找，纯咨询不必建卡。
2. 确认当前任务、实际检出和本轮允许的操作。需要时用 wk repo status <name> 核对本地基线。
3. 选择本仓指南和适用 Skill。确认检查内容后才用 wk check run <id>。
4. 结束时更新原卡，给出证据和下一步。按需查看 wk workflow task、skill 或 review。
公共方法不扩大授权。遇到本仓限制或权限冲突时遵守更严格的边界。`,
	"task": `用 wk task list --query 关键词 找到任务。新任务用 wk task new <id>，材料留在任务的 local/。
直属子任务用 wk task new <父ID>/<子ID> 创建，wk task list --parent <父ID> 查询。状态、负责人、验收及授权分别核对。
在任务目录用 wk prime 核对当前 ID、卡片和规则入口。定位不明时先确认工作区和完整 ID。Kind 由本仓定义。
用 wk task prime <id> 恢复，按需用 wk task show <id> 核对原文。确认输入版本、保留范围和实际检出。
当前状态只保留一处。planned 计划中，active 进行中，blocked 受阻，review 待评审，done 已完成。unknown 需读原卡。
用 wk task update <id> --status active --next "下一步" --if-match <revision> 更新。并发变化时重读。旧卡先用 --dry-run 预览。
在“本轮工作”段按需记基线、候选、决定、证据和关联任务，保留历史。用 wk task prime <id> --handoff 生成交接摘要。`,
	"skill": `先查本仓选择表与 wk skill list。按当前目标用 wk skill show <name> 读取主责方法，切换环节时重新判断。
可重复的方法用 wk skill new <name> 建在本仓，补充适用场景、操作边界和验证步骤，再用 wk skill check 核对。
一次性证据放任务，长期结论回原有文档。不要复制到个人目录或把文件存在视为宿主已启用。`,
	"review": `写明基线、候选、实际取用版本与复现条件。附评审入口、验证范围、未覆盖项、待决问题和下一步。
构建与实际测试、机器检查与人工认可、局部验收与整体集成、交付与正式发布分别留据。检查成功不改变状态。
确认交接双方均能取件。返工时保留原反馈、指定起点、需排除的版本和保护项，再按原场景复验。
每次重新核对操作授权，不从旧记录推断新的写入或发布权限。`,
}

func Workflow(topic string) (string, error) {
	text, ok := topics[topic]
	if !ok {
		return "", fmt.Errorf("unknown workflow topic %q", topic)
	}
	return text, nil
}
