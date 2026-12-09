# frozen_string_literal: true

# Run at `gem install` time by ext/skillterm/Rakefile (a Rake "extension", so
# no C compiler or `make` is needed; rake ships with Ruby). It downloads
# the prebuilt skillterm binary that matches this gem's version from GitHub
# releases, verifies it against the published .sha256 file, and installs it as
# exe/skillterm-bin (exe/skillterm-bin.exe on Windows).
#
# Release assets are named skillterm-<version>-<rust target>.tar.gz (.zip on
# Windows) with a sibling .sha256 file; see release/package.sh.
#
# A checksum mismatch aborts the installation. If there is no binary for this
# platform (or the download fails) the gem still installs and falls back to a
# `skillterm` on PATH, e.g. from `cargo install skillterm`.

require "digest"
require "fileutils"
require "open-uri"
require "rbconfig"
require "tmpdir"

require_relative "../../lib/skillterm" unless defined?(Skillterm::VERSION)

GITHUB_REPO = "agentskillspro/skillterm" unless defined?(GITHUB_REPO)
VERSION = Skillterm::VERSION unless defined?(VERSION)

class ChecksumMismatch < StandardError; end

def log(message)
  puts "[skillterm] #{message}"
end

# Rust target triple of the release asset for this machine, or nil.
def release_target
  os = RbConfig::CONFIG["host_os"]
  cpu = RbConfig::CONFIG["host_cpu"]
  arm = cpu.match?(/arm64|aarch64/i)
  x64 = cpu.match?(/x86_64|amd64|x64/i)
  case os
  when /darwin/i
    return "aarch64-apple-darwin" if arm
    return "x86_64-apple-darwin" if x64
  when /linux/i
    return "aarch64-unknown-linux-musl" if arm
    return "x86_64-unknown-linux-musl" if x64
  when /mswin|mingw|cygwin/i
    return "x86_64-pc-windows-msvc" if x64
  end
  nil
end

def windows?
  RbConfig::CONFIG["host_os"].match?(/mswin|mingw|cygwin/i)
end

def fetch(url, dest)
  URI.parse(url).open("rb", "User-Agent" => "skillterm-gem/#{VERSION}") do |remote|
    File.binwrite(dest, remote.read)
  end
end

def extract(archive, dir)
  ok = if archive.end_with?(".zip")
         if windows?
           system("powershell", "-NoProfile", "-Command",
                  "Expand-Archive -Force -LiteralPath '#{archive}' -DestinationPath '#{dir}'")
         else
           system("unzip", "-q", "-o", archive, "-d", dir)
         end
       else
         system("tar", "-xzf", archive, "-C", dir)
       end
  raise "could not extract #{File.basename(archive)}" unless ok
end

def install_binary
  target = release_target
  unless target
    log "no prebuilt binary for #{RbConfig::CONFIG['host_os']}/#{RbConfig::CONFIG['host_cpu']}"
    return false
  end

  ext = target.include?("windows") ? "zip" : "tar.gz"
  asset = "skillterm-#{VERSION}-#{target}.#{ext}"
  # SKILLTERM_DOWNLOAD_BASE points at a mirror of the GitHub release assets
  # (same layout: <base>/v<version>/<asset>).
  root = ENV.fetch("SKILLTERM_DOWNLOAD_BASE", "https://github.com/#{GITHUB_REPO}/releases/download")
  base = "#{root.chomp('/')}/v#{VERSION}"

  Dir.mktmpdir("skillterm-gem-") do |tmp|
    archive = File.join(tmp, asset)
    sums = File.join(tmp, "#{asset}.sha256")
    log "downloading #{base}/#{asset}"
    fetch("#{base}/#{asset}", archive)
    fetch("#{base}/#{asset}.sha256", sums)

    expected = File.read(sums).split.first.to_s.downcase
    actual = Digest::SHA256.file(archive).hexdigest
    unless expected.match?(/\A[0-9a-f]{64}\z/) && expected == actual
      raise ChecksumMismatch, "checksum mismatch for #{asset}: expected #{expected}, got #{actual}"
    end
    log "sha256 verified (#{actual})"

    out = File.join(tmp, "out")
    FileUtils.mkdir_p(out)
    extract(archive, out)
    name = windows? ? "skillterm.exe" : "skillterm"
    src = File.join(out, name)
    raise "#{name} not found in #{asset}" unless File.file?(src)

    exe_dir = File.expand_path("../../exe", __dir__)
    dst = File.join(exe_dir, windows? ? "skillterm-bin.exe" : "skillterm-bin")
    FileUtils.mkdir_p(exe_dir)
    FileUtils.cp(src, dst)
    FileUtils.chmod(0o755, dst)
    log "installed #{dst}"
  end
  true
end

begin
  installed = install_binary
rescue ChecksumMismatch => e
  abort "[skillterm] ERROR: #{e.message}. Refusing to install an unverified binary."
rescue StandardError => e
  warn "[skillterm] WARNING: could not install the prebuilt binary: #{e.message}"
  installed = false
end

unless installed
  warn "[skillterm] The gem will use a `skillterm` found on PATH instead."
  warn "[skillterm] Install one with `cargo install skillterm` or from https://github.com/#{GITHUB_REPO}/releases"
end
