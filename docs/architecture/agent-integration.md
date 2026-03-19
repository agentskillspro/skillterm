# Agent Integration Specification

This document captures the validated integration approach for Claude Code as the agent runtime.

## Validated: February 2026

All tests passed successfully. This is the production-ready integration specification.

## Claude Code CLI Flags

### Essential Flags

| Flag | Purpose | Required |
|------|---------|----------|
| `--print` / `-p` | Non-interactive mode | Yes |
| `--output-format json` | Structured JSON output | Yes |
| `--model sonnet` | Model selection | Yes |
| `--dangerously-skip-permissions` | Bypass permission prompts | Yes (for automation) |
| `--system-prompt <content>` | Inject skill instructions | Yes |

### Optional Flags

| Flag | Purpose | When to Use |
|------|---------|-------------|
| `--add-dir <path>` | Allow access to directory | When writing outside cwd |
| `--allowedTools <tools>` | Restrict available tools | For security |
| `--append-system-prompt <text>` | Add to default system prompt | Alternative to full replacement |
| `--max-budget-usd <amount>` | Cost control | Production |

## Invocation Pattern

### Basic Skill Generation

```bash
claude --print \
  --output-format json \
  --model sonnet \
  --dangerously-skip-permissions \
  --system-prompt "$(cat skill-creator.md)" \
  "Generate a SKILL.md for 'curl'. Save to ~/.skillterm/skills/curl/SKILL.md"
```

### With SaaS Detection

```bash
claude --print \
  --output-format json \
  --model sonnet \
  --dangerously-skip-permissions \
  --system-prompt "$(cat skill-creator.md)

$(cat saas-detector.md)" \
  "Generate a SKILL.md for 'stripe'. Search for documentation first. Save to ~/.skillterm/skills/stripe/SKILL.md"
```

## JSON Output Format

```json
{
  "type": "result",
  "subtype": "success",
  "is_error": false,
  "duration_ms": 51529,
  "duration_api_ms": 64646,
  "num_turns": 4,
  "result": "Human-readable summary of what was done",
  "session_id": "uuid-for-continuation",
  "total_cost_usd": 0.12794895,
  "usage": {
    "input_tokens": 22,
    "output_tokens": 2576,
    "server_tool_use": {
      "web_search_requests": 2,
      "web_fetch_requests": 1
    }
  }
}
```

### Key Fields

| Field | Type | Description |
|-------|------|-------------|
| `type` | string | Always "result" |
| `subtype` | string | "success" or "error" |
| `is_error` | bool | Error indicator |
| `result` | string | Summary of actions taken |
| `session_id` | string | UUID for session continuation |
| `total_cost_usd` | float | Total cost of this invocation |
| `duration_ms` | int | Wall-clock time |
| `usage.server_tool_use` | object | Tool usage counts |

## Rust Implementation

### Agent Invocation

```rust
use std::process::Command;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct AgentOutput {
    #[serde(rename = "type")]
    pub output_type: String,
    pub subtype: String,
    pub is_error: bool,
    pub result: String,
    pub session_id: String,
    pub total_cost_usd: f64,
    pub duration_ms: u64,
}

pub struct ClaudeCodeAgent {
    model: String,
    skills_dir: PathBuf,
}

impl ClaudeCodeAgent {
    pub fn generate_skill(&self, tool_name: &str) -> Result<AgentOutput> {
        let skill_creator = fs::read_to_string(
            self.skills_dir.join("skill-creator/SKILL.md")
        )?;

        let saas_detector = fs::read_to_string(
            self.skills_dir.join("saas-detector/SKILL.md")
        )?;

        let system_prompt = format!("{}\n\n{}", skill_creator, saas_detector);

        let output_path = format!(
            "~/.skillterm/skills/{}/SKILL.md",
            tool_name
        );

        let prompt = format!(
            "Generate a SKILL.md for '{}'. \
             First check if it's a SaaS product using saas-detector. \
             If SaaS, search for documentation first. \
             Follow skill-creator format exactly. \
             Save to {}",
            tool_name, output_path
        );

        let output = Command::new("claude")
            .arg("--print")
            .arg("--output-format").arg("json")
            .arg("--model").arg(&self.model)
            .arg("--dangerously-skip-permissions")
            .arg("--system-prompt").arg(&system_prompt)
            .arg(&prompt)
            .output()?;

        let result: AgentOutput = serde_json::from_slice(&output.stdout)?;
        Ok(result)
    }
}
```

## Performance Characteristics

### Measured (from tests)

| Operation | Duration | Turns | Cost |
|-----------|----------|-------|------|
| Simple query | 8-10s | 1 | ~$0.03 |
| File creation | 14s | 3 | ~$0.08 |
| CLI skill (curl) | 100s | 6 | ~$0.21 |
| SaaS skill (vercel) | 95s | 7 | ~$0.28 |

### Recommendations

- **Timeout**: 180s for simple skills, 300s for SaaS skills
- **Model**: `sonnet` for best cost/quality balance
- **Budget**: Set `--max-budget-usd 0.50` for safety

## Error Handling

### Common Errors

| Error | Cause | Solution |
|-------|-------|----------|
| `exit code 1` | Invalid flag or prompt | Check flag syntax |
| `permission_denials` in output | Missing permissions | Use `--dangerously-skip-permissions` |
| Timeout | Complex task | Increase timeout |
| Empty result | Tool not found | Check tool installation |

### Error Detection

```rust
if output.is_error || output.subtype != "success" {
    return Err(Error::AgentFailed(output.result));
}
```

## Security Considerations

### For Development

```bash
# Full access for testing
--dangerously-skip-permissions
```

### For Production

```bash
# Restricted access
--allowedTools "WebSearch,WebFetch,Bash,Read,Write" \
--add-dir ~/.skillterm/skills
```

## Working Directory Behavior

- Agent runs from current working directory
- Use absolute paths in prompts for reliability
- `--add-dir` grants access to additional directories

## Next Steps

1. **Phase 1**: Build `skillterm-agent` crate with this integration
2. **Phase 2**: Wire up CLI commands
3. **Phase 3**: Add caching to avoid regenerating skills

## Test Commands

```bash
# Verify Claude Code is working
claude --print --output-format json --model sonnet "Say hello"

# Test skill generation
claude --print --output-format json --model sonnet \
  --dangerously-skip-permissions \
  --system-prompt "$(cat skills/skill-creator/SKILL.md)" \
  "Generate a SKILL.md for 'wget'. Save to /tmp/test-skills/wget/SKILL.md"
```
