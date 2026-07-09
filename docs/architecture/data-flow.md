# Data Flow

This document details how data flows through Skillterm for common operations.

## Tab Completion Flow

The most frequent operation: user presses tab in their shell.

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ 1. USER INPUT                                                                │
│                                                                              │
│    Terminal: aws s3 cp <TAB>                                                │
│    COMP_LINE="aws s3 cp "                                                   │
│    COMP_POINT=10                                                            │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 2. SHELL HOOK                                                                │
│                                                                              │
│    _skillterm_complete() {                                                  │
│        completions=$(skillterm complete --shell zsh "$BUFFER" "$CURSOR")    │
│        _describe 'skillterm' completions                                    │
│    }                                                                         │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 3. CLI PARSING                                                               │
│                                                                              │
│    CompleteCommand {                                                        │
│        line: "aws s3 cp ",                                                  │
│        cursor_pos: 10,                                                      │
│        shell: Zsh,                                                          │
│    }                                                                         │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 4. CONTEXT PARSING                                                           │
│                                                                              │
│    CompletionContext {                                                      │
│        line: "aws s3 cp ",                                                  │
│        cursor_pos: 10,                                                      │
│        words: ["aws", "s3", "cp"],                                          │
│        current_word_index: 3,  // After "cp"                                │
│        command: "aws",                                                       │
│        subcommand: Some("s3"),                                              │
│    }                                                                         │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 5. SKILL LOOKUP                                                              │
│                                                                              │
│    storage.load("aws-s3") ──▶ Check ~/.skillterm/skills/aws-s3/             │
│                                                                              │
│    ┌─ Cache Hit ──────────────────────────────────────────┐                 │
│    │  Return cached Skill                                  │                 │
│    └───────────────────────────────────────────────────────┘                │
│                                                                              │
│    ┌─ Cache Miss ─────────────────────────────────────────┐                 │
│    │  1. Check registry for "aws-s3"                       │                 │
│    │  2. If found, download and cache                      │                 │
│    │  3. If not, return None (basic completions only)      │                 │
│    └───────────────────────────────────────────────────────┘                │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 6. COMPLETION GENERATION                                                     │
│                                                                              │
│    CompletionGenerator::generate(context, skill)                            │
│                                                                              │
│    Based on skill content + current position:                               │
│    - "cp" is S3 copy command                                                │
│    - Next argument: source (s3:// or local path)                            │
│    - Suggest: s3://, ./, ../, common paths                                  │
│                                                                              │
│    Output: ["s3://", "./", "../", "--recursive", "--exclude"]               │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 7. OUTPUT                                                                    │
│                                                                              │
│    stdout:                                                                   │
│    s3://    -- S3 URI prefix                                                │
│    ./       -- Current directory                                            │
│    ../      -- Parent directory                                             │
│    --recursive -- Copy recursively                                          │
│                                                                              │
│    Shell displays completions to user                                        │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Timing Constraints

Tab completion must be fast:

| Phase | Target | Max |
|-------|--------|-----|
| Shell hook | <10ms | 50ms |
| CLI parse | <5ms | 20ms |
| Cache lookup | <10ms | 50ms |
| Generation | <20ms | 100ms |
| **Total** | **<50ms** | **200ms** |

Network calls (registry, LLM) are avoided during completion.

## Skill Generation Flow

When user generates a new skill from documentation.

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ 1. USER COMMAND                                                              │
│                                                                              │
│    $ skillterm generate kubectl                                              │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 2. INTENT DETECTION                                                          │
│                                                                              │
│    QueryProcessor::classify("kubectl")                                       │
│                                                                              │
│    ┌─ CLI_COMMAND ─────────────────────────────────────────┐                │
│    │  Has man page: man -k kubectl → yes                   │                │
│    │  Result: QueryType::CliCommand                        │                │
│    └───────────────────────────────────────────────────────┘                │
│                                                                              │
│    ┌─ SAAS_PRODUCT ────────────────────────────────────────┐                │
│    │  Matches pattern: aws, gcloud, stripe, gh             │                │
│    │  Result: QueryType::SaasProduct(SaaSInfo)             │                │
│    └───────────────────────────────────────────────────────┘                │
│                                                                              │
│    ┌─ UNKNOWN ─────────────────────────────────────────────┐                │
│    │  No man page, no SaaS match                           │                │
│    │  Result: QueryType::Unknown (web search needed)       │                │
│    └───────────────────────────────────────────────────────┘                │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 3. DOCUMENTATION GATHERING                                                   │
│                                                                              │
│    ┌─ Man Page Parser ─────────────────────────────────────┐                │
│    │  $ man kubectl | parse                                │                │
│    │                                                        │                │
│    │  ManPage {                                            │                │
│    │    name: "kubectl",                                   │                │
│    │    synopsis: "kubectl [command] [TYPE] [NAME] ...",   │                │
│    │    description: "kubectl controls the Kubernetes...", │                │
│    │    options: [                                         │                │
│    │      { long: "--namespace", short: "-n", ... },       │                │
│    │      { long: "--output", short: "-o", ... },          │                │
│    │    ],                                                  │                │
│    │    examples: [                                        │                │
│    │      "kubectl get pods",                              │                │
│    │      "kubectl describe pod my-pod",                   │                │
│    │    ],                                                  │                │
│    │  }                                                     │                │
│    └───────────────────────────────────────────────────────┘                │
│                                                                              │
│    ┌─ Web Docs (if enabled) ───────────────────────────────┐                │
│    │  1. Search: "kubectl documentation site:kubernetes.io"│                │
│    │  2. Fetch top 3 results                               │                │
│    │  3. Parse HTML to markdown                            │                │
│    │  4. Extract relevant sections                         │                │
│    │                                                        │                │
│    │  WebDoc {                                             │                │
│    │    url: "https://kubernetes.io/docs/...",             │                │
│    │    title: "kubectl Cheat Sheet",                      │                │
│    │    content: "...",                                    │                │
│    │  }                                                     │                │
│    └───────────────────────────────────────────────────────┘                │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 4. CONTEXT ASSEMBLY                                                          │
│                                                                              │
│    DocContext {                                                              │
│        command: "kubectl",                                                   │
│        command_type: CliCommand,                                            │
│        synopsis: "kubectl [command] [TYPE] [NAME] [flags]",                 │
│        description: "kubectl controls the Kubernetes cluster manager",      │
│        options: [...],                                                      │
│        examples: [...],                                                     │
│        web_docs: [...],                                                     │
│        saas_info: None,                                                     │
│    }                                                                         │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 5. LLM SKILL GENERATION                                                      │
│                                                                              │
│    provider.generate_skill(doc_context)                                      │
│                                                                              │
│    ┌─ Prompt Construction ─────────────────────────────────┐                │
│    │  System: You are a CLI documentation expert...        │                │
│    │                                                        │                │
│    │  User: Generate a SKILL.md for "kubectl"              │                │
│    │                                                        │                │
│    │  Context:                                              │                │
│    │  - Synopsis: {synopsis}                                │                │
│    │  - Description: {description}                          │                │
│    │  - Options: {options}                                  │                │
│    │  - Examples: {examples}                                │                │
│    │  - Web docs: {web_docs}                                │                │
│    │                                                        │                │
│    │  Requirements:                                         │                │
│    │  - YAML frontmatter with name and description          │                │
│    │  - Common operations with examples                     │                │
│    │  - Options reference table                             │                │
│    │  - Best practices                                      │                │
│    └───────────────────────────────────────────────────────┘                │
│                                                                              │
│    ┌─ LLM Response ────────────────────────────────────────┐                │
│    │  ---                                                   │                │
│    │  name: kubectl                                         │                │
│    │  description: Kubernetes CLI for managing clusters...  │                │
│    │  ---                                                   │                │
│    │                                                        │                │
│    │  ## Overview                                           │                │
│    │  ...                                                   │                │
│    └───────────────────────────────────────────────────────┘                │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 6. VALIDATION & STORAGE                                                      │
│                                                                              │
│    ┌─ Skill Parsing ───────────────────────────────────────┐                │
│    │  Parse YAML frontmatter                                │                │
│    │  Validate required fields                              │                │
│    │  Parse markdown content                                │                │
│    └───────────────────────────────────────────────────────┘                │
│                                                                              │
│    ┌─ Storage ─────────────────────────────────────────────┐                │
│    │  mkdir -p ~/.skillterm/skills/kubectl/                │                │
│    │  write SKILL.md                                       │                │
│    │  update index                                          │                │
│    └───────────────────────────────────────────────────────┘                │
│                                                                              │
│    Output: "Skill 'kubectl' generated successfully!"                        │
└─────────────────────────────────────────────────────────────────────────────┘
```

## SaaS Detection Flow

Special handling for SaaS products like AWS, GCP, Stripe.

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ INPUT: skillterm generate stripe                                             │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ SAAS DETECTOR                                                                │
│                                                                              │
│    SaaSDetector::detect("stripe")                                           │
│                                                                              │
│    Known patterns:                                                           │
│    ┌────────────┬────────────────────────────────────────────────┐          │
│    │ aws        │ Amazon Web Services CLI                         │          │
│    │ gcloud     │ Google Cloud SDK                                │          │
│    │ az         │ Microsoft Azure CLI                             │          │
│    │ stripe     │ Stripe CLI                                      │  ◀── Match│
│    │ gh         │ GitHub CLI                                      │          │
│    │ heroku     │ Heroku CLI                                      │          │
│    │ vercel     │ Vercel CLI                                      │          │
│    └────────────┴────────────────────────────────────────────────┘          │
│                                                                              │
│    Result: SaaSInfo {                                                        │
│        name: "Stripe",                                                       │
│        cli_prefix: "stripe",                                                 │
│        doc_base_url: "https://stripe.com/docs/stripe-cli",                  │
│        doc_patterns: ["https://stripe.com/docs/stripe-cli/..."],            │
│    }                                                                         │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ DOCUMENTATION FETCHING                                                       │
│                                                                              │
│    1. Try known doc URLs:                                                    │
│       GET https://stripe.com/docs/stripe-cli                                │
│                                                                              │
│    2. Parse HTML:                                                            │
│       - Extract command reference                                            │
│       - Extract examples                                                     │
│       - Extract authentication info                                          │
│                                                                              │
│    3. Supplement with web search:                                            │
│       Search: "stripe cli commands reference"                               │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ CONTEXT ASSEMBLY (SaaS-specific)                                             │
│                                                                              │
│    DocContext {                                                              │
│        command: "stripe",                                                    │
│        command_type: SaasProduct,                                           │
│        saas_info: Some(SaaSInfo { ... }),                                   │
│        web_docs: [                                                          │
│            WebDoc { url: "stripe.com/docs/...", ... },                      │
│        ],                                                                   │
│        // Man page likely empty for SaaS CLIs                               │
│        synopsis: None,                                                       │
│        options: [],                                                         │
│    }                                                                         │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
                    [Continue to LLM Generation]
```

## Registry Sync Flow

Background synchronization of installed skills.

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ TRIGGER: Auto-sync timer or manual `skillterm update`                        │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 1. GATHER LOCAL SKILLS                                                       │
│                                                                              │
│    ~/.skillterm/skills/                                                      │
│    ├── kubectl/  (version: 1.0.0, source: registry)                        │
│    ├── aws-s3/   (version: 1.2.0, source: registry)                        │
│    └── my-skill/ (version: -, source: local)  ◀── Skip local-only          │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 2. CHECK REGISTRY FOR UPDATES                                                │
│                                                                              │
│    POST https://api.claudeskillspro.com/v1/skills/check-updates              │
│    Body: {                                                                   │
│        "skills": [                                                           │
│            { "name": "kubectl", "version": "1.0.0" },                       │
│            { "name": "aws-s3", "version": "1.2.0" }                         │
│        ]                                                                     │
│    }                                                                         │
│                                                                              │
│    Response: {                                                               │
│        "updates": [                                                          │
│            { "name": "kubectl", "latest": "1.1.0", "current": "1.0.0" }     │
│        ]                                                                     │
│    }                                                                         │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 3. DOWNLOAD UPDATES                                                          │
│                                                                              │
│    For each update:                                                          │
│                                                                              │
│    GET https://api.claudeskillspro.com/v1/skills/kubectl/1.1.0               │
│    Response: Skill bundle (tar.gz)                                          │
│                                                                              │
│    Extract to: ~/.skillterm/skills/kubectl/                                 │
│    Update index                                                              │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 4. REPORT                                                                    │
│                                                                              │
│    Updated 1 skill:                                                          │
│    - kubectl: 1.0.0 → 1.1.0                                                 │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Data Persistence

### Local Storage Layout

```
~/.skillterm/
├── config.toml                 # User configuration
├── skills/                     # Installed skills
│   ├── kubectl/
│   │   ├── SKILL.md
│   │   └── .metadata.json      # Source, version, timestamps
│   └── aws-s3/
│       └── SKILL.md
├── cache/
│   ├── man/                    # Parsed man pages (JSON)
│   │   ├── kubectl.json
│   │   └── curl.json
│   ├── docs/                   # Fetched web docs
│   │   └── {url_hash}.json
│   └── registry/
│       └── index.json          # Registry metadata cache
├── auth/
│   └── token.enc               # Encrypted auth token
└── logs/
    └── skillterm.log           # Debug logs (if enabled)
```

### Metadata Format

```json
// ~/.skillterm/skills/kubectl/.metadata.json
{
  "name": "kubectl",
  "version": "1.1.0",
  "source": "registry",
  "source_url": "https://api.claudeskillspro.com/v1/skills/kubectl",
  "installed_at": "2025-02-20T10:30:00Z",
  "updated_at": "2025-02-20T10:30:00Z",
  "checksum": "sha256:abc123..."
}
```
