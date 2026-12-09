# frozen_string_literal: true

Gem::Specification.new do |spec|
  spec.name = "skillterm"
  spec.version = "0.1.0"
  spec.authors = ["AgentSkillsPro"]
  spec.email = ["contact@agentskillspro.com"]

  spec.summary = "Make your coding agent fluent in any CLI: generate and install Agent Skills (SKILL.md)."
  spec.description = <<~DESC
    skillterm writes Agent Skills (SKILL.md) for any CLI from its --help, man page
    or docs using the LLM you already have, installs verified skills from the
    community registry, AgentSkillsPro, GitHub or any git URL, and adds Ctrl+G
    command assist and skill-powered Tab completion to your shell. This gem
    downloads the prebuilt skillterm binary for your platform from GitHub
    releases at install time and verifies its SHA-256 checksum.
  DESC
  spec.homepage = "https://skillterm.agentskillspro.com"
  spec.license = "MIT"
  spec.required_ruby_version = ">= 2.7.0"

  repo_uri = "https://github.com/agentskillspro/skillterm"
  spec.metadata["homepage_uri"] = spec.homepage
  spec.metadata["source_code_uri"] = repo_uri
  spec.metadata["changelog_uri"] = "#{repo_uri}/blob/main/CHANGELOG.md"
  spec.metadata["bug_tracker_uri"] = "#{repo_uri}/issues"
  # rubygems_mfa_required is deliberately not set: the release workflow pushes
  # with an API key (GEM_HOST_API_KEY) and cannot answer an OTP prompt. If you
  # move to RubyGems trusted publishing, consider enabling it. See RELEASING.md.

  # LICENSE and README.md live in this directory. CHANGELOG.md is copied from
  # the repository root by the release workflow before `gem build`; it is
  # included when present.
  spec.files = Dir["lib/**/*.rb", "exe/*", "ext/skillterm/*.rb", "ext/skillterm/Rakefile"] +
               %w[LICENSE README.md CHANGELOG.md].select { |f| File.exist?(File.join(__dir__, f)) }
  spec.bindir = "exe"
  spec.executables = ["skillterm"]
  spec.require_paths = ["lib"]

  # Not a C extension: the Rakefile downloads and verifies the binary
  # (ext/skillterm/install_binary.rb), so installing needs no compiler or make.
  spec.extensions = ["ext/skillterm/Rakefile"]
  # Runs that Rakefile at install time (rake is bundled with Ruby anyway).
  spec.add_dependency "rake", ">= 12"
end
