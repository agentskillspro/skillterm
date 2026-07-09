class Skillterm < Formula
  desc "Agentic terminal assistant that generates and installs Claude Agent Skills"
  homepage "https://skillterm.claudeskillspro.com"
  version "0.1.0"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/claudeskillspro/skillterm/releases/download/v0.1.0/skillterm-darwin-arm64.tar.gz"
      sha256 "PLACEHOLDER_SHA256_DARWIN_ARM64"
    else
      url "https://github.com/claudeskillspro/skillterm/releases/download/v0.1.0/skillterm-darwin-x86_64.tar.gz"
      sha256 "PLACEHOLDER_SHA256_DARWIN_X86_64"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/claudeskillspro/skillterm/releases/download/v0.1.0/skillterm-linux-arm64.tar.gz"
      sha256 "PLACEHOLDER_SHA256_LINUX_ARM64"
    else
      url "https://github.com/claudeskillspro/skillterm/releases/download/v0.1.0/skillterm-linux-x86_64.tar.gz"
      sha256 "PLACEHOLDER_SHA256_LINUX_X86_64"
    end
  end

  def install
    bin.install "skillterm"
  end

  def caveats
    <<~EOS
      To enable shell integration, add to your shell config:

        # Bash (~/.bashrc or ~/.bash_profile)
        eval "$(skillterm init bash)"

        # Zsh (~/.zshrc)
        eval "$(skillterm init zsh)"

        # Fish (~/.config/fish/config.fish)
        skillterm init fish | source

      To generate your first skill:
        skillterm generate kubectl
    EOS
  end

  test do
    assert_match "skillterm", shell_output("#{bin}/skillterm --version")
  end
end
