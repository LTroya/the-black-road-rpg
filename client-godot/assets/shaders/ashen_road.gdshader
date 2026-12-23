shader_type spatial;
render_mode specular_disabled;

// The chart and this packed control texture are baked from the same world-space paths.
// R is the exposed soil, G the fungal bloom, B sunlight, A windblown ash.
uniform float half_extent = 80.0;
uniform sampler2D field : filter_linear_mipmap, repeat_disable;
uniform sampler2D earth : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
uniform sampler2D turf : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
uniform sampler2D slate : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
varying vec2 ground;

void vertex() {
	ground = VERTEX.xz;
	float edge = max(abs(ground.x), abs(ground.y));
	VERTEX.y -= 11.0 * smoothstep(half_extent, half_extent + 9.0, edge);
}

// Reflect the edges of the painted swatches. Two offset scales keep repeated marks apart.
vec2 tile(vec2 p) {
	return abs(fract(p * 0.5) * 2.0 - 1.0);
}

void fragment() {
	vec2 p = ground;
	vec4 f = texture(field, p / (half_extent * 2.0) + 0.5);
	vec2 warp = (f.ba - vec2(0.5)) * 0.037;
	vec2 cross_grain = mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8)) * p;
	vec3 dust = texture(earth, tile(p / 5.1 + warp + 0.27)).rgb;
	vec3 moss = texture(turf, tile(cross_grain / 5.8 - warp + 0.35)).rgb;
	vec3 brush = texture(slate, tile(cross_grain / 6.5 + warp * 0.7)).rgb;
	vec3 second = texture(turf, tile(p / 9.7 + warp)).rgb;
	vec3 chips = texture(earth, tile(cross_grain / 3.35 + 0.43)).rgb;
	float rock = dot(brush, vec3(0.3, 0.55, 0.15));
	float light = smoothstep(0.04, 0.98, f.b);
	float ash = clamp(f.a * 0.74 + 0.12, 0.0, 1.0);
	float ragged = (moss.g - 0.29) * 0.66 + (rock - 0.46) * 1.5;
	float path = smoothstep(0.06, 0.93, f.r - ragged);
	vec3 clay = mix(dust, chips, 0.22 + 0.31 * (1.0 - light)) * vec3(0.96, 1.04, 1.16);
	clay = mix(clay, brush * vec3(0.88, 0.82, 0.8), ash * 0.77);
	clay = mix(clay, brush * vec3(0.71, 0.63, 0.78), f.g * 0.85);
	vec3 grass = mix(moss, second, smoothstep(0.18, 0.95, f.a + (1.0 - f.b) * 0.34));
	grass *= mix(vec3(0.9, 1.0, 1.14), vec3(0.77, 0.87, 1.46), ash);
	grass = mix(grass, grass.bgr * vec3(1.28, 0.8, 1.05), f.g * 0.73);
	vec3 color = mix(grass, clay, path);
	color *= mix(vec3(0.5, 0.61, 0.76), vec3(1.08, 1.08, 1.07), light);
	color *= 1.0 - 0.64 * smoothstep(half_extent - 2.2, half_extent + 3.0, max(abs(p.x), abs(p.y)));
	color *= 1.0 + (rock - 0.48) * 0.77;
	float chasm = smoothstep(half_extent, half_extent + 11.0, max(abs(p.x), abs(p.y)));
	ALBEDO = mix(color * 0.71, vec3(0.065, 0.09, 0.12), chasm);
	EMISSION = vec3(0.025, 0.053, 0.077) * chasm;
	ROUGHNESS = 0.97;
}
