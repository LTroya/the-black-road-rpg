// Every part uses the same vertex-paint channels. UV.x carries local light emission.
// UV.y weights wind at the ends of blades, pennants and flames. Roots stay planted.
uniform sampler2D grain : source_color, filter_linear_mipmap, repeat_enable;
uniform float half_extent = 80.0;
uniform sampler2D field : filter_linear_mipmap, repeat_disable;
varying vec3 world;
#ifdef CUTAWAY
uniform vec3 hero_focus = vec3(0.0, -100.0, 0.0);
varying vec3 sightline;
#endif

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
#ifdef CUTAWAY
	sightline = normalize(MAIN_CAM_INV_VIEW_MATRIX[3].xyz - hero_focus);
#endif
	float ripple = sin(TIME * 1.7 + world.z * 1.55 + world.x * 0.77);
	float curl = sin(world.x * 2.2 + world.y * 2.5 - TIME * 2.8);
	vec3 wind = vec3(0.064, -0.009, 0.021) * (ripple + 0.36 * curl);
	if (UV.y < 0.0) {
		wind = vec3(0.09 * sin(TIME * 7.0 + world.z * 6.0), 0.13 * sin(TIME * 11.0 + world.x * 5.2), 0.02 * curl);
	}
#ifdef SANCTUARY
	if (UV.y >= 2.0) {
		wind = vec3(0.014 * ripple, 0.017 * curl, 0.015 * curl) * (UV.y - 1.9);
	}
#endif
	VERTEX += (vec4(wind * abs(UV.y), 0.0) * MODEL_MATRIX).xyz;
}

void fragment() {
#ifdef CUTAWAY
	// Screen-door cutaway around the camera-to-hero ray. Surfaces beyond the
	// character, the paving and the shadow under the hero remain untouched.
	vec3 offset = world - hero_focus;
	float ahead = dot(offset, sightline);
	if (ahead > 0.0 && world.y > 0.18 && hero_focus.y > -50.0) {
		float radius = length(offset - ahead * sightline);
#ifdef SANCTUARY
		float edge = smoothstep(1.04, 1.81, radius);
#else
		float edge = smoothstep(0.76, 1.34, radius);
#endif
		float fade = (1.0 - edge) * smoothstep(0.0, 0.76, ahead);
		float threshold = fract(52.982 * fract(dot(FRAGCOORD.xy, vec2(0.06711, 0.00584))));
		if (threshold < fade) {
			discard;
		}
	}
#endif
	vec4 f = texture(field, world.xz / (half_extent * 2.0) + 0.5);
	vec2 plane = world.xz + world.y * vec2(0.56, -0.42);
	float stone = texture(grain, plane * 0.48).r;
	float stain = texture(grain, plane * 0.17 + 0.23).r;
	float light = smoothstep(0.04, 0.98, f.b + world.y * 0.07);
	vec3 tint = mix(vec3(0.58, 0.68, 0.82), vec3(1.09, 1.08, 1.06), light);
	tint *= 1.0 - 0.55 * smoothstep(half_extent - 2.0, half_extent + 8.0, max(abs(world.x), abs(world.z)));
#ifdef SANCTUARY
	vec3 color = COLOR.rgb * (0.758 + (stone - 0.47) * 0.78 + (stain - 0.47) * 0.74);
	color *= mix(0.85, 1.0, smoothstep(0.0, 0.51, world.y));
#else
	vec3 color = COLOR.rgb * (1.0 + (stone - 0.47) * 1.44 + (stain - 0.47) * 1.1);
	// Age the walking surfaces more than the painted crests of the ruins.
	float low = 1.0 - smoothstep(0.04, 0.65, world.y);
	float patina = smoothstep(0.37, 0.62, stain + (f.a - 0.5) * 0.12);
	vec3 old = mix(vec3(0.53, 0.54, 0.54), vec3(0.76, 0.72, 0.65), patina);
	color *= mix(vec3(0.77), old, low);
#endif
	ALBEDO = color * tint;
	ROUGHNESS = 0.91;
	EMISSION = COLOR.rgb * UV.x * (0.94 + 0.15 * sin(TIME * 2.0 + world.z));
#ifdef SANCTUARY
	// UV.y >= 2 marks the fountain. The bowl, falling streams and foam move independently.
	if (UV.y >= 2.0) {
		float wave = sin(world.y * 10.0 + world.z * 6.0 + TIME * 5.3) * 0.18;
		float caustic = texture(grain, world.xz * 0.67 + vec2(TIME * 0.091, wave * 0.41)).r;
		ALBEDO = COLOR.rgb * (0.6 + wave + caustic * 0.5);
		EMISSION += vec3(0.53, 0.89, 0.81) * smoothstep(0.57, 0.69, caustic) * 0.48;
	}
#endif
}
