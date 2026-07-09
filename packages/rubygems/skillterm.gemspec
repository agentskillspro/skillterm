# frozen_string_literal: true

Gem::Specification.new do |spec|
  spec.name = "skillterm"
  spec.version = "0.1.0"
  spec.authors = ["ClaudeSkillPro"]
  spec.email = ["contact@claudeskillspro.com"]

  spec.summary = "Agentic terminal assistant that generates and installs Claude Agent Skills"
  spec.description = <<~DESC
    Skillterm transforms your terminal into an intelligent assistant.
    It uses Claude Code or Codex as an agent runtime to automatically generate
    comprehensive CLI documentation (skills) from man pages, web documentation,
    and SaaS APIs.
  DESC
  spec.homepage = "https://skillterm.claudeskillspro.com"
  spec.license = "MIT"
  spec.required_ruby_version = ">= 2.7.0"

  repo_uri = "https://github.com/claudeskillspro/skillterm"
  spec.metadata["homepage_uri"] = spec.homepage
  spec.metadata["source_code_uri"] = repo_uri
  spec.metadata["changelog_uri"] = "#{repo_uri}/blob/main/CHANGELOG.md"
  spec.metadata["bug_tracker_uri"] = "#{repo_uri}/issues"
  spec.metadata["rubygems_mfa_required"] = "true"

  spec.files = Dir["lib/**/*", "exe/**/*", "ext/**/*", "LICENSE", "README.md"]
  spec.bindir = "exe"
  spec.executables = ["skillterm"]
  spec.require_paths = ["lib"]

  # Native extension for downloading binary during installation
  spec.extensions = ["ext/skillterm/extconf.rb"]
end
