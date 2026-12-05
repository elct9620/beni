# frozen_string_literal: true

module BeniCoverage
  # A citation of mruby's source names the symbols carrying its evidence
  # beside the file, (`symbol`, `vendor/mruby/<path>`), so it can be held
  # to the source on every supported release rather than to one
  # release's lines. A Ruby method is cited as `Class#method`.
  module Citations
    CITED = %r{((?:`[\w#:.]+`,[\s/*#!]*)*)`vendor/mruby/([\w./-]+\.\w+)`}

    module_function

    # Every citation the text files git tracks under +root+ make that no
    # tree holds, leaving out the paths in +skip+.
    def scan(root, trees, skip: [])
      (tracked_text(root) - skip).flat_map { |path| drift(path, File.read(File.join(root, path)), trees) }
    end

    # The C names the citations in the text files git tracks under
    # +root+ give as evidence, leaving out the paths in +skip+: a
    # function, macro, type, or field, never a Ruby method.
    def names(root, skip: [])
      (tracked_text(root) - skip).flat_map { |path| named(File.read(File.join(root, path))) }.uniq.sort
    end

    def named(text)
      text.scan(CITED).flat_map { |symbols, _file| symbols.scan(/`(\w+)`/).flatten }
    end

    def tracked_text(root)
      IO.popen(["git", "-C", root, "ls-files", "-z"], &:read).split("\0").select do |path|
        full = File.join(root, path)
        File.file?(full) && !File.binread(full, 8192).include?("\0")
      end
    end

    # Citations in +text+ that no tree holds — empty when every one
    # does. A citation holds when, in some tree, its file contains every
    # symbol it names; a file cited without a symbol holds nowhere.
    def drift(path, text, trees)
      text.scan(CITED).filter_map do |symbols, file|
        names = symbols.scan(/`([\w#:.]+)`/).flatten
        next "#{path}: vendor/mruby/#{file} is cited without a symbol" if names.empty?

        missing = trees.map { |tree| missing(File.join(tree, file), names) }.min_by(&:size)
        next if missing.empty?

        "#{path}: #{missing.join(", ")} not found in vendor/mruby/#{file} on any supported release"
      end
    end

    # The +names+ +file+ does not contain, every one when it is absent.
    def missing(file, names)
      return names unless File.file?(file)

      source = File.read(file)
      names.reject do |name|
        name.split(/#|::|\./).all? { |part| source.match?(/\b#{Regexp.escape(part)}\b/) }
      end
    end
  end
end
