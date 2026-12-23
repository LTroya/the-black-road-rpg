shader_type spatial;
render_mode specular_disabled;

uniform sampler2D ripples : filter_linear_mipmap, repeat_enable;
uniform float half_extent = 24.0;
varying vec2 river;

void vertex() {
	river = VERTEX.xz;
}

void fragment() {
	vec2 p = river;
	vec2 stream = vec2(TIME * 0.044, TIME * 0.019);
	float chop = texture(ripples, p * vec2(0.037, 0.18) + stream).r;
	float wave = texture(ripples, p * vec2(0.071, 0.22) - stream + chop * 0.11).r;
	float distance_to_wall = max(abs(p.x), abs(p.y)) - half_extent;
	float foam = 1.0 - smoothstep(1.5, 3.45, distance_to_wall + wave * 1.73 + chop * 0.73);
	float shallow = 1.0 - smoothstep(1.4, 10.0, distance_to_wall + wave * 2.3);
	vec3 color = mix(vec3(0.085, 0.22, 0.29), vec3(0.17, 0.54, 0.56), shallow);
	float crest = smoothstep(0.58, 0.68, chop * wave + foam * 0.55);
	ALBEDO = mix(color * (0.52 + 0.86 * wave), vec3(0.73, 0.94, 0.86), crest * 0.77);
	EMISSION = color * 0.13;
}
