# frozen_string_literal: true

require "open3"
require "rbconfig"

# Skillterm - AI-powered CLI skill generator using Claude Code agents
#
# This module provides a Ruby wrapper for the skillterm binary.
#
# @example Running skillterm
#   Skillterm.run("--version")
#   Skillterm.run("list")
#   Skillterm.run("generate", "kubectl")
#
module Skillterm
  VERSION = "0.1.0"

  class Error < StandardError; end
  class BinaryNotFoundError < Error; end
  class ExecutionError < Error; end

  class << self
    # Get the path to the skillterm binary
    #
    # @return [String] path to the binary
    # @raise [BinaryNotFoundError] if binary cannot be found
    def binary_path
      @binary_path ||= find_binary
    end

    # Run skillterm with the given arguments
    #
    # @param args [Array<String>] arguments to pass to skillterm
    # @return [Boolean] true if command succeeded
    #
    # @example
    #   Skillterm.run("--version")
    #   Skillterm.run("generate", "kubectl")
    #
    def run(*args)
      system(binary_path, *args)
    end

    # Run skillterm and capture output
    #
    # @param args [Array<String>] arguments to pass to skillterm
    # @return [Array] [stdout, stderr, status]
    #
    # @example
    #   stdout, stderr, status = Skillterm.capture("--version")
    #   puts stdout if status.success?
    #
    def capture(*args)
      Open3.capture3(binary_path, *args)
    end

    # Run skillterm and return output as string
    #
    # @param args [Array<String>] arguments to pass to skillterm
    # @return [String] stdout output
    # @raise [ExecutionError] if command fails
    #
    def output(*args)
      stdout, stderr, status = capture(*args)
      unless status.success?
        raise ExecutionError, "skillterm failed: #{stderr}"
      end
      stdout
    end

    # Clear cached binary path (mainly for testing)
    def reset!
      @binary_path = nil
    end

    private

    def find_binary
      binary_name = windows? ? "skillterm.exe" : "skillterm"

      # Check in gem's exe directory (installed by extconf.rb)
      gem_bin = File.join(__dir__, "..", "exe", "skillterm-bin")
      return gem_bin if File.executable?(gem_bin)

      # Check alternative gem location
      gem_bin_alt = File.join(__dir__, "..", "exe", binary_name)
      return gem_bin_alt if File.executable?(gem_bin_alt)

      # Check in user's local bin
      local_bin = File.join(Dir.home, ".local", "bin", binary_name)
      return local_bin if File.executable?(local_bin)

      # Check in cargo bin
      cargo_bin = File.join(Dir.home, ".cargo", "bin", binary_name)
      return cargo_bin if File.executable?(cargo_bin)

      # Check system PATH
      path_dirs = ENV["PATH"]&.split(File::PATH_SEPARATOR) || []
      path_dirs.each do |dir|
        bin_path = File.join(dir, binary_name)
        return bin_path if File.executable?(bin_path)
      end

      raise BinaryNotFoundError, <<~MSG
        skillterm binary not found.

        Searched in:
          - #{File.join(__dir__, "..", "exe")}
          - #{local_bin}
          - #{cargo_bin}
          - System PATH

        Try reinstalling the gem:
          gem install skillterm

        Or install via cargo:
          cargo install skillterm
      MSG
    end

    def windows?
      RbConfig::CONFIG["host_os"] =~ /mswin|mingw|cygwin/i
    end
  end
end
