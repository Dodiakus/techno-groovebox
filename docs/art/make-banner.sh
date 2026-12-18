#!/usr/bin/env bash
# Writes docs/images/banner.svg: the animated README banner (a step grid with a
# playhead running at 128 BPM). Run from the repository root:  bash docs/art/make-banner.sh
set -euo pipefail
out="docs/images/banner.svg"

colors=(FF6940 FFC446 F472B6 66D9FF 528CFF 84E678 AA6EFF FF5CC8)
# Steps (0-15) per track: kick, clap, snare, closed hat, open hat, perc, bass, synth.
rows=(
  "0 4 8 12"
  "4 12"
  "7 13"
  "1 3 5 7 9 11 13 15"
  "2 6 10 14"
  "3 10"
  "2 3 6 7 10 11 14 15"
  "3 11"
)
x0=724; y0=92; pitch=30; cell=24
bar=1.875 # one bar of 16ths at 128 BPM, in seconds

{
cat <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 420" width="1280" height="420" role="img" aria-label="Techno Groovebox: make techno with your DJ controller">
<style>
  .t { font-family: 'Segoe UI Variable Display', 'Segoe UI', Inter, 'Helvetica Neue', Arial, sans-serif; }
  .mono { font-family: Consolas, 'SF Mono', Menlo, monospace; }
  .ph { animation: ph 1.875s steps(16, end) infinite; }
  @keyframes ph { from { transform: translateX(0); } to { transform: translateX(480px); } }
  .col { opacity: .88; animation: hit 1.875s ease-out infinite; }
  @keyframes hit { 0% { opacity: 1; } 28% { opacity: .88; } 100% { opacity: .88; } }
  .bloom { opacity: 0; animation: bloom 1.875s ease-out infinite; }
  @keyframes bloom { 0% { opacity: .95; } 30% { opacity: 0; } 100% { opacity: 0; } }
  .scope { animation: scope 3.75s linear infinite; }
  @keyframes scope { from { transform: translateX(0); } to { transform: translateX(-1280px); } }
  .beat { animation: beat .46875s ease-out infinite; }
  @keyframes beat { 0% { opacity: 1; } 70% { opacity: .3; } 100% { opacity: .3; } }
  @media (prefers-reduced-motion: reduce) { .ph, .col, .bloom, .scope, .beat { animation: none; } }
</style>
<defs>
  <radialGradient id="glowA" cx="80%" cy="8%" r="60%"><stop offset="0" stop-color="#2EE6C5" stop-opacity=".17"/><stop offset="1" stop-color="#2EE6C5" stop-opacity="0"/></radialGradient>
  <radialGradient id="glowB" cx="6%" cy="105%" r="62%"><stop offset="0" stop-color="#AA6EFF" stop-opacity=".30"/><stop offset="1" stop-color="#AA6EFF" stop-opacity="0"/></radialGradient>
  <radialGradient id="glowC" cx="58%" cy="115%" r="38%"><stop offset="0" stop-color="#FF5CC8" stop-opacity=".16"/><stop offset="1" stop-color="#FF5CC8" stop-opacity="0"/></radialGradient>
  <pattern id="dots" width="22" height="22" patternUnits="userSpaceOnUse"><circle cx="1" cy="1" r="1" fill="#fff" fill-opacity=".05"/></pattern>
  <linearGradient id="fade" x1="0" x2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset=".18" stop-color="#fff"/><stop offset=".82" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>
  <mask id="scopeMask"><rect width="1280" height="420" fill="url(#fade)"/></mask>
  <filter id="soft" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="7"/></filter>
  <clipPath id="frame"><rect width="1280" height="420" rx="24"/></clipPath>
  <linearGradient id="panel" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#171922"/><stop offset="1" stop-color="#111319"/></linearGradient>
</defs>
<g clip-path="url(#frame)">
  <rect width="1280" height="420" fill="#0B0C10"/>
  <rect width="1280" height="420" fill="url(#glowA)"/>
  <rect width="1280" height="420" fill="url(#glowB)"/>
  <rect width="1280" height="420" fill="url(#glowC)"/>
  <rect width="1280" height="420" fill="url(#dots)"/>

  <g class="t">
    <rect x="80" y="62" width="268" height="30" rx="15" fill="#2EE6C5" fill-opacity=".08" stroke="#2EE6C5" stroke-opacity=".45"/>
    <text x="214" y="82" text-anchor="middle" font-size="12.5" font-weight="600" letter-spacing="2" fill="#2EE6C5">OPEN SOURCE · RUST · WINDOWS</text>
    <text x="76" y="182" font-size="90" font-weight="800" letter-spacing="3">
      <tspan fill="#FF6940">T</tspan><tspan fill="#FFC446">E</tspan><tspan fill="#F472B6">C</tspan><tspan fill="#66D9FF">H</tspan><tspan fill="#528CFF">N</tspan><tspan fill="#84E678">O</tspan>
    </text>
    <text x="80" y="246" font-size="50" font-weight="300" letter-spacing="13" fill="#FFFFFF">GROOVEBOX</text>
    <text x="80" y="302" font-size="25" font-weight="500" fill="#E6E8EF">Make techno with your DJ controller.</text>
    <text x="80" y="336" font-size="15.5" fill="#8C92A3">Drum machine + synths  ·  Pioneer DDJ-200  ·  any MIDI controller</text>
  </g>

  <rect x="700" y="62" width="522" height="288" rx="18" fill="url(#panel)" stroke="#fff" stroke-opacity=".07"/>
EOF

# Step numbers above the beats.
for c in 0 4 8 12; do
  x=$((x0 + c * pitch + cell / 2))
  printf '  <text class="mono" x="%d" y="84" text-anchor="middle" font-size="10" fill="#6B7080">%d</text>\n' "$x" $((c + 1))
done

# Track colour tabs.
for r in "${!colors[@]}"; do
  y=$((y0 + r * pitch))
  printf '  <rect x="711" y="%d" width="4" height="%d" rx="2" fill="#%s" fill-opacity=".9"/>\n' "$y" "$cell" "${colors[$r]}"
done

# Empty cells (beats 1 and 3 darker, like the app).
echo '  <g>'
for r in "${!colors[@]}"; do
  for c in $(seq 0 15); do
    x=$((x0 + c * pitch)); y=$((y0 + r * pitch))
    if (( (c / 4) % 2 == 0 )); then f="#1B1E27"; else f="#222531"; fi
    printf '    <rect x="%d" y="%d" width="%d" height="%d" rx="6" fill="%s"/>\n' "$x" "$y" "$cell" "$cell" "$f"
  done
done
echo '  </g>'

# Playhead (behind the lit cells).
cat <<EOF
  <g class="ph">
    <rect x="$((x0 - 3))" y="$((y0 - 6))" width="30" height="$((8 * pitch + 6))" rx="8" fill="#fff" fill-opacity=".07"/>
    <rect x="$((x0 + 4))" y="$((y0 - 6))" width="16" height="2.5" rx="1.25" fill="#2EE6C5"/>
  </g>
EOF

# Lit cells, one group per column so each flashes when the playhead reaches it.
for c in $(seq 0 15); do
  delay=$(awk -v c="$c" -v b="$bar" 'BEGIN { printf "%.4f", c * b / 16 }')
  cells=""; blooms=""
  for r in "${!colors[@]}"; do
    for s in ${rows[$r]}; do
      [[ "$s" == "$c" ]] || continue
      x=$((x0 + c * pitch)); y=$((y0 + r * pitch))
      cells+=$(printf '\n    <rect x="%d" y="%d" width="%d" height="%d" rx="6" fill="#%s"/><rect x="%d" y="%d" width="%d" height="9" rx="6" fill="#fff" fill-opacity=".16"/>' "$x" "$y" "$cell" "$cell" "${colors[$r]}" "$x" "$y" "$cell")
      blooms+=$(printf '\n    <rect x="%d" y="%d" width="%d" height="%d" rx="8" fill="#%s"/>' $((x - 3)) $((y - 3)) $((cell + 6)) $((cell + 6)) "${colors[$r]}")
    done
  done
  [[ -n "$cells" ]] || continue
  printf '  <g class="bloom" filter="url(#soft)" style="animation-delay:%ss">%s\n  </g>\n' "$delay" "$blooms"
  printf '  <g class="col" style="animation-delay:%ss">%s\n  </g>\n' "$delay" "$cells"
done

# Tempo light in the panel corner, blinking on every beat.
cat <<'EOF'
  <circle class="beat" cx="1197" cy="80" r="4" fill="#2EE6C5"/>
  <text class="t" x="1186" y="84" text-anchor="end" font-size="11" font-weight="600" letter-spacing="1.5" fill="#6B7080">128 BPM</text>
EOF

# Oscilloscope line along the bottom: kick-like bursts every 160 px, 2560 px long so it can scroll.
path=$(awk 'BEGIN {
  printf "M0 392";
  for (x = 0; x <= 2560; x += 4) {
    t = x % 160;
    env = exp(-t / 46);
    y = 392 - 15 * env * sin(t / (3.2 + t * 0.06)) - 2.2 * sin(x / 9.0) * (1 - env);
    printf " L%d %.1f", x, y;
  }
}')
cat <<EOF
  <g mask="url(#scopeMask)">
    <path class="scope" d="$path" fill="none" stroke="#2EE6C5" stroke-opacity=".55" stroke-width="2" stroke-linejoin="round"/>
  </g>
  <rect width="1280" height="420" rx="24" fill="none" stroke="#fff" stroke-opacity=".08"/>
</g>
</svg>
EOF
} > "$out"
echo "wrote $out ($(wc -c < "$out") bytes)"
