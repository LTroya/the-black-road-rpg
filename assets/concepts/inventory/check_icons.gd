extends SceneTree
## Run in the isolated import project created by package.mjs, never against the live client.
## Check resources by path and only include verified sources in the portable archive.

const ROOT := "res://BlackRoadIcons/"
var sources: Array[String] = ["keys.json", "README.md"]


func _initialize() -> void:
	var keys: Array = JSON.parse_string(FileAccess.get_file_as_string(ROOT + "keys.json"))
	for style in ["painted", "journal", "wayfinder"]:
		var paths := {}
		for key in keys:
			var path: String = style + "/" + key + (".svg" if style == "wayfinder" else ".tres")
			var art := load(ROOT + path) as Texture2D
			if art == null or art.get_width() < 24 or art.get_height() < 24:
				_fail(path)
				return
			if art is AtlasTexture:
				var bounds := Rect2(Vector2.ZERO, art.atlas.get_size())
				if not art.filter_clip or not bounds.encloses(art.region):
					_fail("Atlas bounds " + path)
					return
				var sheet: String = art.atlas.resource_path.trim_prefix(ROOT)
				if not sources.has(sheet):
					sources.append(sheet)
			elif style != "wayfinder":
				_fail("Expected an AtlasTexture in " + path)
				return
			if paths.has(art.resource_path):
				_fail("Duplicate resource " + path)
				return
			paths[art.resource_path] = true
			sources.append(path)
		print("Loaded ", paths.size(), " ", style, " textures")
	var archive := ZIPPacker.new()
	var dest := ProjectSettings.globalize_path("res://../Black-Road-icons.zip").simplify_path()
	if archive.open(dest) != OK:
		_fail(dest)
		return
	for path in sources:
		var bytes := FileAccess.get_file_as_bytes(ROOT + path)
		if bytes.is_empty() or archive.start_file("BlackRoadIcons/" + path) != OK \
				or archive.write_file(bytes) != OK or archive.close_file() != OK:
			_fail(path)
			return
	if archive.close() != OK:
		_fail(dest)
		return
	print("Packed ", sources.size(), " files to ", dest)
	quit()


func _fail(problem: String) -> void:
	push_error(problem)
	quit(1)
