# Homebrew formula template for fusion-cli.
# The release-homebrew.yml workflow renders this file (version + sha256) and
# pushes it to the dahai80/homebrew-tap tap on every stable release.
# Users install with: brew install dahai80/tap/fusion-cli-dahai
class FusionCliDahai < Formula
  desc "One CLI, Control All Fusion-MLX Local AI Ecosystem"
  homepage "https://github.com/dahai80/fusion-cli"
  version "0.5.3"
  license "Apache-2.0"
  # Binary-only distribution: bottles are disabled on purpose; the formula
  # installs the prebuilt release tarball (same artifact as install.sh).

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/dahai80/fusion-cli/releases/download/v#{version}/fusion-darwin-arm64.tar.gz"
      sha256 "__SHA256_DARWIN_ARM64__"
    end
  end

  on_linux do
    if Hardware::CPU.intel? && Hardware::CPU.is_64_bit?
      url "https://github.com/dahai80/fusion-cli/releases/download/v#{version}/fusion-linux-x86_64.tar.gz"
      sha256 "__SHA256_LINUX_X86_64__"
    end
  end

  def install
    # Release tarballs ship the bare binary named after the artifact
    # (e.g. fusion-darwin-arm64), not a directory.
    if OS.mac?
      bin.install "fusion-darwin-arm64" => "fusion"
    else
      bin.install "fusion-linux-x86_64" => "fusion"
    end
  end

  def caveats
    <<~EOS
      The `fusion` command is installed to Homebrew's bin directory.
      Config lives at ~/.fusion/config.toml.
    EOS
  end

  test do
    assert_match "fusion-cli", shell_output("#{bin}/fusion version")
  end
end
