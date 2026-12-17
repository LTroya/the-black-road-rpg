class_name TitanAltar
extends Node3D
## A Titan's summoning altar, placed where `Welcome.altars[].pos` says. Presentation only: the
## server checks distance, the stone and whether the Titan already walks.

const EMBER := Color(1.0, 0.55, 0.16)
const DORMANT := Color(0.45, 0.42, 0.40)

var boss_id: String = ""
var awakenable: bool = true
var in_range: bool = false
var _seal_mat: StandardMaterial3D = null
var _shard: MeshInstance3D = null
var _light: OmniLight3D = null
var _label: Label3D = null
var _title: String = "Titan Altar"
var _stone_name: String = ""
## Summoning stones the local hero carries (-1 = sandbox hero, awakens for free).
var stones_carried: int = -1
var _time: float = 0.0


func setup(altar: Dictionary) -> void:
	boss_id = str(altar.get("boss_id", ""))
	_title = "Altar of %s" % str(altar.get("display_name", "the Titan"))
	position = altar.get("pos", Vector3.ZERO)
	_stone_name = str(altar.get("summoning_item_name", "summoning stone"))
	stones_carried = int(altar.get("stones_carried", -1))
	_build()
	set_ready(bool(altar.get("ready", true)))


func _build() -> void:
	var stone := _mat(Color(0.30, 0.26, 0.23), 0.92)
	var dark := _mat(Color(0.12, 0.10, 0.09), 0.95)
	var gold := _mat(Color(0.80, 0.58, 0.24), 0.4)
	gold.metallic = 0.9
	_add_cylinder(Vector3(0.0, 0.2, 0.0), 2.3, 2.6, 0.4, 6, dark)
	_add_cylinder(Vector3(0.0, 0.55, 0.0), 1.7, 1.9, 0.3, 6, stone)
	_add_cylinder(Vector3(0.0, 1.15, 0.0), 0.9, 1.05, 0.9, 6, stone)
	_add_cylinder(Vector3(0.0, 1.64, 0.0), 1.15, 1.0, 0.1, 6, gold)
	# Broken horn-pillars at the corners of the dais.
	for i in range(4):
		var a := TAU * (float(i) + 0.5) / 4.0
		var pillar := _add_box(Vector3(cos(a) * 2.0, 1.1, sin(a) * 2.0), Vector3(0.45, 1.4 + 0.5 * float(i % 2), 0.45), stone)
		pillar.rotation = Vector3(0.0, -a, 0.18 * (1.0 if i % 2 == 0 else -1.0))

	_seal_mat = StandardMaterial3D.new()
	_seal_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_seal_mat.albedo_color = EMBER
	var seal := MeshInstance3D.new()
	var torus := TorusMesh.new()
	torus.inner_radius = 1.45
	torus.outer_radius = 1.6
	torus.rings = 6
	torus.ring_segments = 4
	seal.mesh = torus
	seal.material_override = _seal_mat
	seal.position = Vector3(0.0, 0.72, 0.0)
	add_child(seal)

	var shard_mat := StandardMaterial3D.new()
	shard_mat.albedo_color = Color(1.0, 0.6, 0.2)
	shard_mat.emission_enabled = true
	shard_mat.emission = EMBER
	shard_mat.emission_energy_multiplier = 2.6
	_shard = MeshInstance3D.new()
	var prism := PrismMesh.new()
	prism.size = Vector3(0.5, 1.0, 0.5)
	_shard.mesh = prism
	_shard.material_override = shard_mat
	_shard.position = Vector3(0.0, 2.4, 0.0)
	add_child(_shard)

	_light = OmniLight3D.new()
	_light.position = Vector3(0.0, 2.6, 0.0)
	_light.light_color = EMBER
	_light.omni_range = 9.0
	add_child(_light)

	_label = Label3D.new()
	_label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	_label.no_depth_test = true
	_label.font_size = 60
	_label.outline_size = 10
	_label.modulate = Color(1.0, 0.82, 0.6)
	_label.position = Vector3(0.0, 3.6, 0.0)
	add_child(_label)


func _process(delta: float) -> void:
	_time += delta
	if is_instance_valid(_shard) and _shard.visible:
		_shard.rotation.y += delta * (2.0 if in_range else 0.7)
		_shard.position.y = 2.4 + sin(_time * 1.8) * 0.16


## `ready` = the Titan sleeps and can be awakened; otherwise the altar's flame is out.
func set_ready(value: bool) -> void:
	awakenable = value
	if _seal_mat == null:
		return
	_shard.visible = awakenable
	_light.light_energy = (3.0 if in_range else 2.0) if awakenable else 0.4
	_seal_mat.albedo_color = (Color(1.0, 0.8, 0.4) if in_range else EMBER) if awakenable else DORMANT
	_refresh_label()


func set_in_range(value: bool) -> void:
	if value == in_range:
		return
	in_range = value
	set_ready(awakenable)


func set_stones(count: int) -> void:
	stones_carried = count
	set_ready(awakenable)


func get_label_text() -> String:
	return _label.text if _label != null else ""


func _refresh_label() -> void:
	if not awakenable:
		_label.text = "%s\nThe Titan walks" % _title
	elif in_range:
		var cost := "sandbox: free" if stones_carried < 0 else "%d × %s" % [stones_carried, _stone_name]
		_label.text = "%s\nPress G to awaken (%s)" % [_title, cost]
	else:
		_label.text = _title


func _add_cylinder(pos: Vector3, top_r: float, bot_r: float, h: float, segs: int, mat: Material) -> void:
	var mi := MeshInstance3D.new()
	var mesh := CylinderMesh.new()
	mesh.top_radius = top_r
	mesh.bottom_radius = bot_r
	mesh.height = h
	mesh.radial_segments = segs
	mi.mesh = mesh
	mi.material_override = mat
	mi.position = pos
	add_child(mi)


func _add_box(pos: Vector3, size: Vector3, mat: Material) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var mesh := BoxMesh.new()
	mesh.size = size
	mi.mesh = mesh
	mi.material_override = mat
	mi.position = pos
	add_child(mi)
	return mi


static func _mat(color: Color, roughness: float) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_color = color
	m.roughness = roughness
	return m
