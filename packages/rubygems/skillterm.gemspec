# frozen_string_literal: true

Gem::Specification.new do |spec|
  spec.name = "skillterm"
  spec.version = "0.1.0"
  spec.authors = ["Neul Labs"]
  spec.email = ["hello@neul-labs.com"]

  spec.summary = "AI-powered CLI skill generator using Claude Code agents"
  spec.description = <<~DESC
    Skillterm transforms your terminal into an intelligent assistant.
    It uses Claude Code or Codex as an agent runtime to automatically generate
    comprehensive CLI documentation (skills) from man pages, web documentation,
    and SaaS APIs.
  DESC
  spec.homepage = "https://github.com/neul-labs/skillterm"
  spec.license = "MIT"
  spec.required_ruby_version = ">= 2.7.0"

  spec.metadata["homepage_uri"] = spec.homepage
  spec.metadata["source_code_uri"] = spec.homepage
  spec.metadata["changelog_uri"] = "#{spec.homepage}/blob/main/CHANGELOG.md"
  spec.metadata["bug_tracker_uri"] = "#{spec.homepage}/issues"
  spec.metadata["rubygems_mfa_required"] = "true"

  spec.files = Dir["lib/**/*", "exe/**/*", "ext/**/*", "LICENSE", "README.md"]
  spec.bindir = "exe"
  spec.executables = ["skillterm"]
  spec.require_paths = ["lib"]

  # Native extension for downloading binary during installation
  spec.extensions = ["ext/skillterm/extconf.rb"]
end
