#!/usr/bin/env ruby
# frozen_string_literal: true

# This extconf downloads the pre-built skillterm binary during gem installation.
# It's executed by RubyGems as part of the native extension build process.

require "open-uri"
require "fileutils"
require "rbconfig"
require "json"
require "tmpdir"

GITHUB_REPO = "claudeskillspro/skillterm"
VERSION = "0.1.0"

def log(message)
  puts "[skillterm] #{message}"
end

def error(message)
  warn "[skillterm] ERROR: #{message}"
end

# Detect the current platform and return [os, arch, extension]
def detect_platform
  os = case RbConfig::CONFIG["host_os"]
       when /darwin/i then "darwin"
       when /linux/i then "linux"
       when /mswin|mingw|cygwin/i then "windows"
       else
         raise "Unsupported operating system: #{RbConfig::CONFIG['host_os']}"
       end

  arch = case RbConfig::CONFIG["host_cpu"]
         when /x86_64|amd64/i then "x86_64"
         when /arm64|aarch64/i then "arm64"
         when /arm/i then "armv7"
         else
           raise "Unsupported architecture: #{RbConfig::CONFIG['host_cpu']}"
         end

  ext = os == "windows" ? "zip" : "tar.gz"

  [os, arch, ext]
end

# Get the latest release version from GitHub API
def get_latest_version
  url = "https://api.github.com/repos/#{GITHUB_REPO}/releases/latest"
  log "Fetching latest version from #{url}"

  response = URI.open(url, "User-Agent" => "skillterm-gem-installer") do |f|
    JSON.parse(f.read)
  end

  response["tag_name"]
rescue StandardError => e
  error "Failed to fetch latest version: #{e.message}"
  "v#{VERSION}"
end

# Download and extract the binary
def download_binary
  os, arch, ext = detect_platform
  target = "skillterm-#{os}-#{arch}"
  version = get_latest_version

  url = "https://github.com/#{GITHUB_REPO}/releases/download/#{version}/#{target}.#{ext}"
  log "Downloading #{target} from #{url}"

  Dir.mktmpdir do |tmpdir|
    archive_path = File.join(tmpdir, "skillterm.#{ext}")

    # Download archive
    begin
      URI.open(url, "rb", "User-Agent" => "skillterm-gem-installer") do |remote|
        File.open(archive_path, "wb") do |local|
          local.write(remote.read)
        end
      end
    rescue OpenURI::HTTPError => e
      raise "Download failed: #{e.message}. URL: #{url}"
    end

    log "Downloaded to #{archive_path}"

    # Extract
    log "Extracting..."
    Dir.chdir(tmpdir) do
      if ext == "zip"
        system("unzip", "-q", archive_path) || raise("unzip failed")
      else
        system("tar", "-xzf", archive_path) || raise("tar extraction failed")
      end
    end

    # Find and install binary
    binary_name = os == "windows" ? "skillterm.exe" : "skillterm"
    binary_src = File.join(tmpdir, binary_name)

    unless File.exist?(binary_src)
      # Try to find it in subdirectories
      found = Dir.glob(File.join(tmpdir, "**", binary_name)).first
      binary_src = found if found
    end

    raise "Binary not found in archive" unless File.exist?(binary_src)

    # Install to gem's exe directory
    exe_dir = File.join(__dir__, "..", "..", "exe")
    FileUtils.mkdir_p(exe_dir)

    binary_dst = File.join(exe_dir, "skillterm-bin")
    FileUtils.cp(binary_src, binary_dst)
    FileUtils.chmod(0o755, binary_dst)

    log "Installed skillterm to #{binary_dst}"
  end
end

# Main installation
begin
  log "Installing skillterm binary..."
  download_binary

  # Create dummy Makefile (required by RubyGems for native extensions)
  File.write("Makefile", <<~MAKEFILE)
    .PHONY: all install clean

    all:
    \t@echo "skillterm binary already downloaded"

    install:
    \t@echo "skillterm binary already installed"

    clean:
    \t@echo "Nothing to clean"
  MAKEFILE

  log "Installation complete!"
rescue StandardError => e
  error "Failed to download binary: #{e.message}"
  error ""
  error "You can install skillterm manually:"
  error "  cargo install skillterm"
  error ""
  error "Or download from:"
  error "  https://github.com/#{GITHUB_REPO}/releases"
  error ""

  # Create a Makefile that will fail gracefully
  File.write("Makefile", <<~MAKEFILE)
    .PHONY: all install

    all:
    \t@echo "WARNING: skillterm binary download failed"
    \t@echo "Install manually: cargo install skillterm"

    install:
    \t@echo "WARNING: skillterm binary not installed"
  MAKEFILE

  # Don't fail the gem installation, just warn
  warn "[skillterm] Binary download failed, but gem installed. Install binary manually."
end
