#!/usr/bin/env bash
# Phase 0: Agent Runtime Validation Script
# Run this before writing any Rust code to validate assumptions

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
TEST_DIR="/tmp/skillterm-validation"
SKILLS_DIR="$PROJECT_ROOT/skills"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

log_info() { echo -e "${GREEN}[INFO]${NC} $1"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $1"; }
log_error() { echo -e "${RED}[ERROR]${NC} $1"; }
log_test() { echo -e "\n${YELLOW}=== TEST: $1 ===${NC}"; }

# Setup
setup() {
    log_info "Setting up test directory: $TEST_DIR"
    rm -rf "$TEST_DIR"
    mkdir -p "$TEST_DIR/skills"
}

# Cleanup
cleanup() {
    log_info "Cleaning up test directory"
    rm -rf "$TEST_DIR"
}

# Check if Claude Code is installed
check_claude_code() {
    log_test "Claude Code Installation"

    if command -v claude &> /dev/null; then
        log_info "Claude Code found: $(which claude)"
        claude --version 2>/dev/null || log_warn "Could not get version"
        return 0
    else
        log_error "Claude Code not found"
        log_info "Install with: npm install -g @anthropic-ai/claude-code"
        return 1
    fi
}

# Check if Codex is installed
check_codex() {
    log_test "Codex Installation"

    if command -v codex &> /dev/null; then
        log_info "Codex found: $(which codex)"
        codex --version 2>/dev/null || log_warn "Could not get version"
        return 0
    else
        log_warn "Codex not found (optional)"
        log_info "Install with: npm install -g @openai/codex"
        return 1
    fi
}

# Test: Basic headless invocation
test_basic_invocation() {
    log_test "Basic Headless Invocation"

    log_info "Testing: claude --print with simple prompt"

    local output
    if output=$(claude --print --prompt "Say hello" 2>&1); then
        log_info "Success! Output:"
        echo "$output" | head -20
        return 0
    else
        log_error "Failed. Output:"
        echo "$output"
        return 1
    fi
}

# Test: File write capability
test_file_write() {
    log_test "File Write Capability"

    log_info "Testing: Agent writing a file"

    local test_file="$TEST_DIR/test-output.txt"
    local output

    if output=$(claude --print \
        --cwd "$TEST_DIR" \
        --prompt "Create a file called test-output.txt containing 'Hello from Claude'" \
        2>&1); then

        if [[ -f "$test_file" ]]; then
            log_info "Success! File created:"
            cat "$test_file"
            return 0
        else
            log_warn "Command succeeded but file not created"
            log_info "Output: $output"
            return 1
        fi
    else
        log_error "Failed. Output:"
        echo "$output"
        return 1
    fi
}

# Test: Web search capability
test_web_search() {
    log_test "Web Search Capability"

    log_info "Testing: Agent using WebSearch"

    local output
    if output=$(claude --print \
        --allowedTools "WebSearch" \
        --prompt "Search for 'kubectl documentation' and tell me the main URL" \
        2>&1); then

        log_info "Success! Output:"
        echo "$output" | head -30
        return 0
    else
        log_error "Failed. Output:"
        echo "$output"
        return 1
    fi
}

# Test: Bash capability
test_bash() {
    log_test "Bash Capability"

    log_info "Testing: Agent using Bash"

    local output
    if output=$(claude --print \
        --allowedTools "Bash" \
        --prompt "Run 'man curl' and extract the first 5 lines of the DESCRIPTION section" \
        2>&1); then

        log_info "Success! Output:"
        echo "$output" | head -30
        return 0
    else
        log_error "Failed. Output:"
        echo "$output"
        return 1
    fi
}

# Test: Skill loading
test_skill_loading() {
    log_test "Skill Loading"

    if [[ ! -f "$SKILLS_DIR/skill-creator/SKILL.md" ]]; then
        log_warn "skill-creator not found at $SKILLS_DIR/skill-creator/SKILL.md"
        return 1
    fi

    log_info "Testing: Loading skill-creator skill"

    local output
    # Note: The exact flag for skill loading needs to be validated
    if output=$(claude --print \
        --cwd "$TEST_DIR/skills" \
        --prompt "Using the skill-creator instructions, generate a minimal skill for the 'echo' command. Just output the SKILL.md content." \
        2>&1); then

        log_info "Success! Output:"
        echo "$output" | head -50
        return 0
    else
        log_error "Failed. Output:"
        echo "$output"
        return 1
    fi
}

# Test: Full skill generation
test_skill_generation() {
    log_test "Full Skill Generation (Manual)"

    log_info "Testing: Generate a skill for 'jq'"

    local output
    local start_time=$(date +%s)

    if output=$(claude --print \
        --cwd "$TEST_DIR/skills" \
        --allowedTools "Bash,WebSearch,WebFetch,Write" \
        --prompt "Generate a SKILL.md file for the 'jq' command.
1. First run 'man jq' or 'jq --help' to understand the tool
2. Create a proper SKILL.md with YAML frontmatter (name, description) and markdown content
3. Save it to jq/SKILL.md in the current directory" \
        2>&1); then

        local end_time=$(date +%s)
        local duration=$((end_time - start_time))

        log_info "Completed in ${duration}s"

        if [[ -f "$TEST_DIR/skills/jq/SKILL.md" ]]; then
            log_info "Success! Skill created at $TEST_DIR/skills/jq/SKILL.md"
            echo "--- SKILL.md Content ---"
            cat "$TEST_DIR/skills/jq/SKILL.md"
            return 0
        else
            log_warn "Command succeeded but skill file not created"
            log_info "Output: $output"
            return 1
        fi
    else
        log_error "Failed. Output:"
        echo "$output"
        return 1
    fi
}

# Discover available flags
discover_flags() {
    log_test "Discovering Claude Code Flags"

    log_info "Running: claude --help"
    claude --help 2>&1 || true

    echo ""
    log_info "Key flags to look for:"
    echo "  --print / -p       : Non-interactive mode"
    echo "  --cwd             : Working directory"
    echo "  --allowedTools    : Tool permissions"
    echo "  --skill           : Load skill file"
    echo "  --context-file    : Load context"
    echo "  --output-format   : JSON output"
}

# Main
main() {
    echo "=============================================="
    echo "  Skillterm Agent Validation Script"
    echo "  Phase 0: Validate before writing Rust code"
    echo "=============================================="
    echo ""

    # Parse args
    local test_name="${1:-all}"

    setup

    case "$test_name" in
        check)
            check_claude_code
            check_codex
            ;;
        discover)
            discover_flags
            ;;
        basic)
            check_claude_code && test_basic_invocation
            ;;
        file)
            check_claude_code && test_file_write
            ;;
        web)
            check_claude_code && test_web_search
            ;;
        bash)
            check_claude_code && test_bash
            ;;
        skill)
            check_claude_code && test_skill_loading
            ;;
        generate)
            check_claude_code && test_skill_generation
            ;;
        all)
            check_claude_code || exit 1
            check_codex || true  # Optional

            echo ""
            log_info "Running all tests..."

            local passed=0
            local failed=0

            test_basic_invocation && ((passed++)) || ((failed++))
            test_file_write && ((passed++)) || ((failed++))
            # test_web_search && ((passed++)) || ((failed++))  # May be slow
            # test_bash && ((passed++)) || ((failed++))

            echo ""
            echo "=============================================="
            echo "  Results: $passed passed, $failed failed"
            echo "=============================================="
            ;;
        *)
            echo "Usage: $0 [check|discover|basic|file|web|bash|skill|generate|all]"
            exit 1
            ;;
    esac

    # Don't cleanup on generate test so we can inspect output
    if [[ "$test_name" != "generate" ]]; then
        cleanup
    fi
}

main "$@"
