# frozen_string_literal: true

# Loaded before every probe, under the mruby release it probes. Each case
# prints its label and what it answers there, or the class of what it
# raises: a message can carry an object address that differs every run.
def probe(label)
  answer = begin
    yield.inspect
  rescue StandardError => e
    "raises #{e.class}"
  end
  puts "#{label}\t#{answer}"
end
