cask "savewell" do
  arch arm: "arm64", intel: "x64"

  version "0.3.0"
  sha256 :no_check # Replace with release SHA-256 checksums when submitting to homebrew-cask

  url "https://github.com/Ahmed-Asif1/Savewell/releases/download/v#{version}/Savewell-v#{version}-macos-#{arch}.tar.gz"
  name "Savewell"
  desc "Calm, safe, byte-exact local game save editor and MCP server for 24 save formats"
  homepage "https://github.com/Ahmed-Asif1/Savewell"

  binary "Savewell/savewell-cli"
  binary "Savewell/Savewell", target: "savewell-desktop"

  caveats <<~EOS
    Because Savewell is an open-source unsigned build, macOS Gatekeeper may ask you to confirm on first launch:
      xattr -dr com.apple.quarantine "$(brew --prefix)/bin/savewell-cli"
  EOS
end
