shader_type spatial;
render_mode specular_disabled;

uniform vec3 slate : source_color = vec3(0.27, 0.32, 0.36);
uniform vec3 brass : source_color = vec3(0.69, 0.52, 0.30);
uniform vec3 moss : source_color = vec3(0.18, 0.25, 0.22);
varying vec2 ground;

void vertex() {
	ground = VERTEX.xz;
}

float hash(vec2 p) {
	vec3 v = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
	v += dot(v, v.yzx + 33.33);
	return fract((v.x + v.y) * v.z);
}

float noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	vec2 s = f*f*(3.0 - 2.0*f);
	return mix(mix(hash(i), hash(i + vec2(1,0)), s.x),
	          mix(hash(i + vec2(0,1)), hash(i + vec2(1)), s.x), s.y);
}

float line(float distance_to_line, float width, float aa) {
	return 1.0 - smoothstep(width, width + aa, abs(distance_to_line));
}

void fragment() {
	vec2 p = ground;
	float aa = max(0.005, length(fwidth(p)) * 0.55);
	float r = length(p);
	float a = atan(p.y, p.x + 0.0001);
	float clouds = noise(p * 0.74) * 0.55 + noise(p * 3.5) * 0.28 + noise(p * 16.0) * 0.17;
	float grain = noise(p * 42.0);
	// Hand-cut stone courses, with wedge-shaped blocks around the brass inlay.
	vec2 block = vec2(p.x / 1.94, p.y / 1.10);
	block.x += 0.5 * mod(floor(block.y), 2.0);
	if (r > 5.65 && r < 6.76) {
		block = vec2(a * 40.0 / TAU, (r - 5.65) / 1.11);
	}
	vec2 edge = min(fract(block), 1.0 - fract(block));
	float joint = min(edge.x, edge.y) + 0.016 * (grain - 0.5);
	vec3 stone = slate * (0.81 + 0.28 * hash(floor(block)) + 0.31 * (clouds - 0.5));
	stone *= 0.61 + 0.39 * smoothstep(0.0, 0.012 + aa, joint);
	stone += slate * 0.095 * line(joint - 0.025, 0.004, aa);
	stone *= 1.0 - 0.28 * smoothstep(5.48, 5.7, r) + 0.15 * smoothstep(6.76, 6.89, r);
	float wear = smoothstep(6.6, 10.0, r + clouds * 2.0);
	stone = mix(stone, moss * (clouds * 0.8 + 0.55), wear * 0.85);
	// A quiet compass rose and engraved distance ticks. A spell's warning ring sits above it.
	float quarter = abs(mod(a + PI / 4.0, PI / 2.0) - PI / 4.0);
	vec2 spoke = vec2(cos(quarter), sin(quarter)) * r;
	float marks = line(r - 5.5, 0.018, aa) + line(r - 5.61, 0.027, aa) + line(r - 6.78, 0.032, aa);
	float tick = abs(mod(a * 96.0 / TAU + 0.5, 1.0) - 0.5) * 0.36;
	marks += line(tick, 0.012, aa) * line(r - 5.37, 0.074, aa);
	vec2 diamond = abs(spoke - vec2(5.93, 0.0));
	marks += line(diamond.x * 0.43 + diamond.y - 0.27, 0.027, aa);
	marks += 0.7 * line(r - 1.56, 0.018, aa) + 0.5 * line(r - 1.66, 0.012, aa);
	float ray = abs(spoke.x - 0.55) * 0.20 + spoke.y;
	marks += line(ray - 0.39, 0.014, aa) * 0.8;
	marks += 0.4 * (1.0 - smoothstep(0.36, 0.39, ray)) * step(0.34, r);
	marks += 0.65 * line(r - 0.34, 0.03, aa);
	float border = max(abs(p.x), abs(p.y));
	marks += line(border - 15.85, 0.055, aa);
	stone = mix(stone, brass, clamp(marks * (clouds * 0.65 + 0.3), 0.0, 0.92));
	stone *= 1.0 - 0.52 * smoothstep(15.9, 16.3, border);
	stone *= 1.0 - 0.31 * smoothstep(4.5, 10.0, r);
	ALBEDO = stone * (0.69 + 0.08 * grain);
	ROUGHNESS = 0.93;
}
