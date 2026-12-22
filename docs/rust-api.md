# The Rust API

`render_speech` is most of it. It also returns the timed sounds, for moving a mouth. The
[README](../README.md) has an example.

<table>
  <thead>
    <tr><th align="left">item</th><th align="left">what it is</th></tr>
  </thead>
  <tbody>
    <tr><td><code>render_speech(text, &amp;opts)</code></td><td>text to samples; deterministic for the same text, voice and seed</td></tr>
    <tr><td><code>speech_duration(text, &amp;opts)</code></td><td>how long saying it would take, in seconds, without synthesizing it</td></tr>
    <tr><td><code>Options</code></td><td><code>voice</code>, <code>lang</code>, <code>lexicon</code>, <code>dictionary</code>, <code>units</code>, <code>sample_rate</code>, <code>seed</code></td></tr>
    <tr><td><code>UnitVoice::parse(bytes)</code></td><td>a unit voice read in place; put it in <code>Options::units</code></td></tr>
    <tr><td><code>Dictionary::parse(bytes)</code></td><td>a pronouncing dictionary read in place; put it in <code>Options::dictionary</code></td></tr>
    <tr><td><code>Voice::man()</code> / <code>woman()</code> / <code>ai()</code></td><td>the three; every field is public, so bend one with struct update syntax</td></tr>
    <tr><td><code>Voice::set(key, value)</code></td><td>one knob by its field name, as the command line does it</td></tr>
    <tr><td><code>text_to_segments(text, lang, &amp;lexicon)</code></td><td>stop after pronunciation, e.g. to cache it</td></tr>
    <tr><td><code>plan_utterance(&amp;segments, &amp;voice)</code></td><td>stop after timing, e.g. for lipsync</td></tr>
    <tr><td><code>render_utterance(&amp;plan, &amp;voice, sr, seed)</code></td><td>the formant synthesizer alone</td></tr>
    <tr><td><code>render_unit_plan(&amp;plan, &amp;voice, &amp;units, sr, seed)</code></td><td>the unit synthesizer alone</td></tr>
    <tr><td><code>UnitStream::new(&amp;plan, &amp;voice, &amp;units, seed)</code></td><td>the same line 32 samples at a time, for a device with no room for it</td></tr>
    <tr><td><code>PHONEMES</code> / <code>parse_phonemes(str)</code></td><td>the inventory, and a phoneme string read into segments <code>plan_utterance</code> takes</td></tr>
    <tr><td><code>encode_wav(&amp;samples, sr)</code></td><td>16-bit mono PCM</td></tr>
  </tbody>
</table>
