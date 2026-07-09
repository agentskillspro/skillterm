# Skillterm Roadmap

## Core Principle

Every skill must be scoped to one of:
1. **CLI Tool** - A specific command-line tool (curl, git, kubectl, docker)
2. **SaaS/Website** - A specific service's CLI or API (AWS, Stripe, GitHub, Vercel)

No generic or multi-purpose skills. Each skill = one tool or one service.

---

## Phase 0: Agent Runtime Validation (Week 1)
**Goal: Prove the headless agent approach works**

### 0.1 Spike: Claude Code Headless Integration
- [x] Test Claude Code `--print` mode manually ✅ VALIDATED
- [x] Verify skill loading via `--system-prompt` flag ✅ VALIDATED (not --skill)
- [x] Test tool permissions (WebSearch, WebFetch, Bash, Write) ✅ ALL WORK
- [x] Measure latency and token usage ✅ See agent-integration.md
- [x] Document actual CLI flags and behavior ✅ docs/architecture/agent-integration.md

```bash
# VALIDATED invocation pattern:
claude --print --output-format json --model sonnet \
  --dangerously-skip-permissions \
  --system-prompt "$(cat skill-creator.md)" \
  "Generate a SKILL.md for 'curl'. Save to ~/.skillterm/skills/curl/SKILL.md"
```

### 0.2 Spike: Codex Headless Integration
- [ ] Test Codex `--quiet --approval-mode full-auto` mode
- [ ] Verify context file loading
- [ ] Compare capabilities with Claude Code
- [ ] Document differences

### 0.3 Deliverable: Agent Capability Matrix ✅ VALIDATED

| Capability | Claude Code | Codex | Notes |
|------------|-------------|-------|-------|
| Headless mode | ✅ `--print` | TBD | Works perfectly |
| Skill/context loading | ✅ `--system-prompt` | TBD | Can inject full skill content |
| WebSearch | ✅ Built-in | TBD | Automatically available |
| WebFetch | ✅ Built-in | TBD | Automatically available |
| Bash execution | ✅ Built-in | TBD | With --dangerously-skip-permissions |
| File write | ✅ Built-in | TBD | With --dangerously-skip-permissions |
| Streaming output | ❌ Not in print mode | TBD | Use session_id for continuation |
| JSON output | ✅ `--output-format json` | TBD | Structured result with cost/usage |

**Exit Criteria:** ✅ ACHIEVED - Working proof-of-concept completed. See docs/architecture/agent-integration.md

---

## Phase 1: Minimal Viable Product ✅ COMPLETE
**Goal: Generate one CLI skill end-to-end**

### 1.1 Bootstrap Skill: skill-creator
- [x] Create `skills/skill-creator/SKILL.md`
- [x] Define SKILL.md format specification
- [x] Test with agent manually ✅ Generated curl, jq, vercel skills
- [x] Iterate based on output quality ✅ Output quality is excellent

### 1.2 Core Rust Crate: skillterm-agent
- [x] Define `AgentRuntime` trait ✅
- [x] Implement `ClaudeCodeRuntime` ✅
- [x] Task construction (prompt, cwd, skills, tools) ✅
- [x] Output parsing ✅
- [x] Error handling ✅

```rust
// Implemented API
pub struct AgentTask {
    pub prompt: String,
    pub cwd: PathBuf,
    pub skills: Vec<PathBuf>,
    pub allowed_tools: Vec<String>,
    pub timeout: Duration,
    pub model: String,
}

pub trait AgentRuntime {
    async fn execute(&self, task: AgentTask) -> Result<AgentOutput>;
    async fn is_available(&self) -> bool;
    fn name(&self) -> &str;
}
```

### 1.3 CLI: `skillterm generate`
- [x] Parse command: `skillterm generate <tool-name>` ✅
- [x] Invoke agent with skill-creator context ✅
- [x] Write output to `~/.skillterm/skills/<tool-name>/SKILL.md` ✅
- [x] Display result to user ✅

### 1.4 Test: Generate curl skill ✅
```bash
skillterm generate curl
# Creates ~/.skillterm/skills/curl/SKILL.md with multi-file skill
```

**Exit Criteria:** ✅ ACHIEVED - `skillterm generate curl` produces a comprehensive multi-file skill.

---

## Phase 2: SaaS Detection ✅ COMPLETE
**Goal: Automatically detect and document SaaS CLIs**

### 2.1 Bootstrap Skill: saas-detector
- [x] Create `skills/saas-detector/SKILL.md` ✅
- [x] Define known SaaS patterns ✅
- [x] Add web search instructions for unknowns ✅
- [x] Add API/authentication detection ✅
- [x] Test with agent ✅

### 2.2 Integration: Enhanced Single-Phase Generation
```bash
# Detect tool type only
skillterm generate stripe --detect-only
# Output: YAML classification with auth/API info

# Full generation (includes detection)
skillterm generate stripe
# Automatically detects SaaS, includes auth setup, API examples
```

**Implementation:** Single-phase with explicit detection output rather than two separate agent calls.
- Agent loads both saas-detector and skill-creator
- Prompt instructs explicit classification before generation
- For SaaS: includes Quick Start, Authentication, API Integration, Environment Variables
- For CLI: uses man pages as PRIMARY source

### 2.3 Test Matrix ✅ ALL PASSED

| Tool | Type | Result |
|------|------|--------|
| `curl` | CLI | ✅ Man pages primary, 5-file skill (2513 lines) |
| `stripe` | SaaS | ✅ Detection: is_saas=true, auth=login_command |
| `gh` | SaaS | ✅ Full skill with auth, API, env vars (2616 lines) |

### 2.4 Generated SaaS Skill Features
- **Quick Start**: signup → install → auth → first command
- **Authentication**: Multiple methods (browser, token, env var)
- **API Integration**: REST/GraphQL examples
- **Environment Variables**: All relevant vars documented
- **Multi-file**: SKILL.md + references/*.md

**Exit Criteria:** ✅ ACHIEVED - `skillterm generate gh` produces comprehensive SaaS skill with auth/API setup.

---

## Phase 3: Shell Integration ✅ COMPLETE
**Goal: Human users can get AI command assistance with Ctrl+G**

### 3.1 CLI Commands
- [x] `skillterm assist "<input>"` - Convert natural language to command ✅
- [x] `skillterm init <shell>` - Output shell integration script ✅

### 3.2 Shell Scripts
- [x] Zsh integration (Ctrl+G widget) ✅
- [x] Bash integration (Ctrl+G binding) ✅
- [x] Fish integration (Ctrl+G binding) ✅

### 3.3 Features
- Natural language → CLI command conversion
- Auto-detects tools mentioned in input (curl, git, docker, etc.)
- Loads relevant skills for context if available
- Fast response (~1-2s with haiku model, ~$0.003/query)
- Clean output for shell capture (no logging in assist mode)

### 3.4 Test Results
```bash
# Setup
eval "$(skillterm init zsh)"

# Examples (all < 2 seconds)
"curl post json to api" → curl -X POST -H "Content-Type: application/json" -d '<json>' <url>
"git commit all with message fix bug" → git add . && git commit -m "fix bug"
"find files larger than 100mb" → find . -type f -size +100M
"docker run nginx on 8080" → docker run -p 8080:80 -v $(pwd):/usr/share/nginx/html nginx
```

### 3.5 Usage
```bash
# Add to ~/.zshrc (or ~/.bashrc, ~/.config/fish/config.fish)
eval "$(skillterm init zsh)"

# Then in terminal:
# 1. Type natural language or partial command
# 2. Press Ctrl+G
# 3. Command appears, ready to edit/execute
```

**Exit Criteria:** ✅ ACHIEVED - Ctrl+G converts natural language to commands.

---

## Phase 4: Skill Management ✅ COMPLETE
**Goal: List, show, remove skills**

### 4.1 Skill Types (skill.rs)
- [x] SkillMetadata struct (parse YAML frontmatter) ✅
- [x] Skill struct (metadata + path + files) ✅
- [x] Version fields: tool-version, api-version, generated ✅

### 4.2 CLI Commands
- [x] `skillterm list` - List installed skills ✅
- [x] `skillterm show <name>` - Display skill content ✅
- [x] `skillterm remove <name>` - Delete skill ✅

### 4.3 Features
```bash
# List all skills
skillterm list
# Output: NAME, VERSION, TOOL-VER, GENERATED, TAGS

# Show skill details
skillterm show gh
# Output: metadata, files, sizes, location

# Remove skill (with confirmation)
skillterm remove curl
skillterm remove curl --force  # skip confirmation
skillterm remove curl --dry-run  # preview

# JSON output for scripting
skillterm list --json
skillterm show gh --json
```

### 4.4 Version Tracking
Updated skill-creator to capture:
- `tool-version`: CLI version from --version (e.g., "8.5.0")
- `api-version`: API version for SaaS (e.g., "2024-12-01")
- `generated`: Date skill was created

**Exit Criteria:** ✅ ACHIEVED - Full skill lifecycle management with version tracking.

---

## Phase 5: Registry Integration (Weeks 7-8)
**Goal: Share and install skills**

### 5.1 Registry Design Decision

**Option A: GitHub-only (simpler)**
- Skills stored in GitHub repos
- `skillterm install gh:user/repo/skill`
- No central service needed

**Option B: First-party + GitHub (richer) — chosen**
- ClaudeSkillPro (CSP) registry service (`https://api.claudeskillspro.com`)
- Search, verified seal, pruf quality scores, evals
- GitHub as an optional secondary source

### 5.2 Core Crate: skillterm-registry
- [x] ClaudeSkillPro API client (search, get, download)
- [ ] Optional: GitHub client (fetch skill from repo)

### 5.3 CLI Commands
- [x] `skillterm install <slug>` (installs from ClaudeSkillPro)
- [x] `skillterm search <query>`
- [x] `skillterm show <slug> --registry`

**Exit Criteria:** Can install verified skills from ClaudeSkillPro.

---

## Phase 6: Polish & Release (Week 9-10)
**Goal: Production-ready release**

### 6.1 Documentation
- [ ] Complete all docs
- [ ] Add examples
- [ ] Record demo GIF

### 6.2 Testing
- [ ] Unit tests for all crates
- [ ] Integration tests
- [ ] Manual testing matrix

### 6.3 Distribution
- [ ] Publish to crates.io
- [ ] GitHub releases with binaries
- [ ] Homebrew formula

### 6.4 Bootstrap Skills Finalization
- [ ] Finalize skill-creator
- [ ] Finalize saas-detector
- [ ] Add more meta-skills if needed

**Exit Criteria:** v0.1.0 released.

---

## Skill Scope Rules

### Valid Skills (One Tool/Service)

```
✓ curl          - CLI tool
✓ git           - CLI tool
✓ kubectl       - CLI tool (Kubernetes)
✓ docker        - CLI tool
✓ aws-s3        - SaaS (AWS S3 service)
✓ aws-ec2       - SaaS (AWS EC2 service)
✓ stripe        - SaaS (Stripe CLI)
✓ gh            - SaaS (GitHub CLI)
✓ vercel        - SaaS (Vercel CLI)
```

### Invalid Skills (Too Broad)

```
✗ cloud-tools   - Too broad (multiple services)
✗ devops        - Too broad (category, not tool)
✗ networking    - Too broad (multiple tools)
✗ aws           - Too broad (should be aws-s3, aws-ec2, etc.)
```

### Naming Convention

| Type | Pattern | Examples |
|------|---------|----------|
| CLI tool | `<command>` | `curl`, `git`, `jq` |
| SaaS with subcommands | `<cli>-<subcommand>` | `aws-s3`, `gcloud-run` |
| SaaS single CLI | `<service>` | `stripe`, `vercel`, `netlify` |

---

## Technical Decisions

### Decision 1: Single vs Multiple Agent Calls

**Option A: Single call (current plan)**
- One agent invocation per skill generation
- Agent handles all steps internally
- Simpler orchestration

**Option B: Multiple calls**
- Separate calls for: detection → research → generation
- More control, more complexity
- Better for debugging

**Recommendation:** Start with Option A, refactor to B if needed.

### Decision 2: Skill Storage Format

**Chosen:** SKILL.md (Claude-compatible)
- YAML frontmatter for metadata
- Markdown body for content
- Compatible with Claude Code skills

### Decision 3: Agent Runtime Priority

1. **Claude Code** - Primary (Anthropic's official CLI)
2. **Codex** - Secondary (OpenAI alternative)
3. **Custom** - Future (pluggable architecture)

---

## Success Metrics

| Metric | Target | Measurement |
|--------|--------|-------------|
| Skill generation time | < 60s | Timer in CLI |
| Skill quality score | > 80% | Manual review rubric |
| Tab completion latency | < 100ms | Profiling |
| Supported CLI tools | > 50 | Bootstrap + generated |
| Supported SaaS CLIs | > 30 | Bootstrap + generated |

---

## Risks & Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Agent API changes | High | Abstract behind trait, version pin |
| Rate limiting | Medium | Caching, backoff, local fallback |
| Poor skill quality | Medium | Iterate on skill-creator prompt |
| Shell compatibility | Low | Test matrix, fallback behavior |

---

## Next Action

**Phase 0: COMPLETE ✅**
Phase 0 validation was successful. All capabilities tested and documented in `docs/architecture/agent-integration.md`.

**Phase 1: COMPLETE ✅**
- skillterm-agent crate implemented with AgentRuntime trait
- ClaudeCodeRuntime working with opus model
- CLI with `skillterm generate <tool>` producing multi-file skills
- Tested: wget, curl generate comprehensive skills

**Phase 2: COMPLETE ✅**
- SaaS detection integrated (--detect-only flag)
- saas-detector skill enhanced with API/auth detection
- skill-creator enhanced with SaaS-specific sections
- Tested: stripe detection, gh (SaaS), curl (CLI) all working

**Phase 3: COMPLETE ✅**
- `skillterm assist` converts natural language to commands
- `skillterm init` outputs shell integration (zsh, bash, fish)
- Ctrl+G keybinding for interactive command generation
- Fast response (~1-2s, ~$0.003/query with haiku)

**Phase 4: COMPLETE ✅**
- `skillterm list` with tag filtering and JSON output
- `skillterm show` with file sizes and content display
- `skillterm remove` with confirmation and dry-run
- Version tracking: tool-version, api-version, generated

**Current: Phase 5 - Registry Integration**
1. Design registry format (GitHub-only or first-party)
2. `skillterm install <name>` from registry/GitHub
3. `skillterm search <query>` to find skills
