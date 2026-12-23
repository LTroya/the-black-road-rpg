"""Cap Stalker. The Inkcap Choir shares its fluted stems, masks, gills and footwork.

The elite and boss fit the same parts to different anatomical landmarks. All dimensions
are in metres, Y points back. The cap is a closed volume with a ribbed underside.
"""

from functools import lru_cache
from math import cos, pi, radians, sin, tau
from pathlib import Path

import bmesh
from mathutils import Matrix, Vector

import brkit as kit

NAME = "cap_stalker"


@lru_cache(None)
def rgb(hex_color):
    """Paint swatches are sRGB. Blender and glTF vertex colors are linear."""
    def linear(n):
        x = n/255
        return x/12.92 if x <= .04045 else ((x+.055)/1.055)**2.4
    return Vector(tuple(linear(n) for n in bytes.fromhex(hex_color)))


def materials(kit):
    pigment = kit.palette_material("Mycelium", roughness=.84)
    # Short broken strokes follow the direction of growth even on a bending root.
    tree = pigment.node_tree
    surface = tree.nodes["Principled BSDF"]
    surface.inputs["Specular IOR Level"].default_value = .21
    color = surface.inputs["Base Color"]
    tint = color.links[0].from_socket
    def step(kind, x, y):
        node = tree.nodes.new("ShaderNode"+kind)
        node.location = (x,y)
        return node
    tint.node.location = (-1060, 0)
    uv = step("TexCoord", -1390, -325)
    along = step("VectorMath", -1170, -325)
    along.operation = 'MULTIPLY'
    along.inputs[1].default_value = (2.5, .81, 1.)
    tree.links.new(uv.outputs["UV"], along.inputs[0])
    brush = step("TexNoise", -953, -325)
    brush.inputs["Scale"].default_value = 72.
    brush.inputs["Detail"].default_value = 3.2
    brush.inputs["Distortion"].default_value = .27
    tree.links.new(along.outputs[0], brush.inputs["Vector"])
    wash = step("MapRange", -725, -325)
    wash.interpolation_type = 'STEPPED'
    for key, value in zip(("From Min","From Max","To Min","To Max","Steps"), (.25,.75,.25,.96,6)):
        wash.inputs[key].default_value = value
    tree.links.new(brush.outputs["Fac"], wash.inputs["Value"])
    painted = step("VectorMath", -503, -100)
    painted.operation = 'SCALE'
    tree.links.new(tint, painted.inputs[0])
    tree.links.new(wash.outputs[0], painted.inputs["Scale"])
    tree.links.new(painted.outputs[0], color)
    return [
        pigment,
        kit.palette_material("Spore", roughness=.44, emission=(.55, .77, .01), emission_strength=.81),
        kit.palette_material("Gill", roughness=.76, emission=(.17, .21, .002), emission_strength=.24),
    ]


class Colony:
    """Keep moving organs separate. A skin can blend several branches within a single mesh."""
    def __init__(self, mats):
        self.parts = {}
        self.mats = mats

    def part(self, name, role, draw, *args, smooth=49):
        bm = bmesh.new()
        draw(bm, *args)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
        for edge in bm.edges:
            edge.smooth = True
        slots = {}
        for f in bm.faces:
            f.material_index = slots.setdefault(self.mats[f.material_index], len(slots))
        self.parts[name] = kit.build_mesh_obj(name, bm, list(slots), smooth), role

    def finish(self, radius, groups, size=1024):
        kit.shade_paint(self.parts, radius)
        return {"parts": self.parts, "paint_atlas": size, "groups": groups}


def rig(spine, arms, legs, cape, back):
    def pair(joints):
        return {side: [(s*x, y, z) for x, y, z in joints] for side, s in kit.mirror_sides()}

    return kit.fitted_rig(spine=spine, arms=pair(arms), legs=pair(legs), cape=cape, back=back)


def studio(height, width, y=0.):
    z = height*.485
    dist = max(height, width)*2.08
    center = (0, y, z)
    return {
        "resolution": 896, "playback_action": "Idle",
        "world_color": (.058, .063, .085), "world_strength": .75,
        "views": [
            ("front", (0, -dist+y, z+dist*.07), center, 60, None),
            ("hero_34", (dist*.53, -dist*.875+y, z+dist*.132), center, 60, None),
            ("back", (-dist*.28, dist+y, z+dist*.145), center, 60, None),
            ("iso_52", (0, y-dist*.616, z+dist*.788), center, 56, None),
        ],
    }


# Deep creases, broad body plane and a broken sunward edge.
VIOLET = ("321b3a", "72496d", "b7829c")
INK = ("21182e", "51334e", "956576")
HAZE = ("4c2d46", "96667d", "ddb49c")
IVORY = ("6d474e", "d6b396", "ffebbf")
ROOT = ("332330", "6b4b48", "b88f76")
WINE = ("39142e", "952045", "f05d63")
PLUM = ("351932", "753155", "ca6673")
LILAC = ("281c39", "673b69", "b96781")
LIME = ("39262d", "9aa615", "e0ed49")
GOLD = ("764235", "d48a61", "ffe9a4")


def tone(palette, t):
    dark, base, light = map(rgb, palette)
    if t < .63:
        return dark.lerp(base, max(0, t/.63))
    return base.lerp(light, min(1, (t-.63)/.37))


def strand(bm, path, radii, palette, *, sides=9, twist=.7, depth=1., light=1., mat=0):
    """Bundled root fibre with a carved, twisting ridge and two narrower striations."""
    rows = []
    for i, (p, u, v) in enumerate(kit.sweep_sections(path)):
        t = i/(len(path)-1)
        ring = []
        for j in range(sides):
            a = tau*j/sides
            b = a + twist*t
            flute = .5*cos(3*a+.3) + .26*sin(5*a) + .24*cos(a-1.)
            r = radii[i]*(1+.093*flute)
            value = .48 + .32*flute + .1*sin(pi*t) + .07*cos(5*i+7*j)
            c = tone(palette, light*value)
            ring.append((p + r*(cos(b)*u + depth*sin(b)*v), c))
        rows.append(ring)
    kit.painted_loft(bm, rows, mat)


def bud(bm, center, radii, palette, *, mat=0, sides=9, roll=0.):
    x, y, z = radii
    rot = Matrix.Rotation(radians(roll), 3, "Y")
    rows = []
    for h in (-.99, -.67, -.08, .54, .89, .997):
        r = (1-h*h)**.5
        rows.append([(Vector(center) + rot @ Vector((x*r*cos(a), y*r*sin(a), z*h)),
                      tone(palette, .61+.19*h+.08*sin(3*a))) for a in (tau*j/sides for j in range(sides))])
    kit.painted_loft(bm, rows, mat)


def root_bundle(bm, points, radii, colors, ropes=3, twist=2., sides=11):
    """Weave tapering tendons around the main mass. Bury the ends in the joints."""
    strand(bm, points, radii, colors[0], twist=twist, sides=sides)
    frames = list(kit.sweep_sections(points))
    for j in range(ropes):
        path, widths = [], []
        for i, (p, u, v) in enumerate(frames):
            t = i/(len(frames)-1)
            a = tau*j/ropes + twist*t - .37
            path.append(p + radii[i]*(.67+.288*sin(pi*t))*(cos(a)*u+sin(a)*v))
            widths.append(radii[i]*(.21+.246*sin(pi*t))*(1.-.11*(j%3)))
        strand(bm, path, widths, colors[1+j%(len(colors)-1)], sides=6, twist=.6)


def mask(bm, origin, scale, lean=0):
    """A knife-shaped face which flares out at the temples. Three long recessed seed cuts."""
    basis = Matrix.Rotation(radians(lean), 3, "X") * scale
    def point(x, y, z):
        return Vector(origin) + basis @ Vector((x, y, z))
    rows = []
    for z, w, d, offset in ((-.219,.009,.011,-.042),(-.164,.026,.035,-.037),(-.061,.056,.062,-.021),
                            (.012,.087,.081,-.008),(.064,.093,.085,0),(.122,.064,.064,.013),
                            (.19,.027,.033,.028),(.235,.005,.009,.036)):
        ring = []
        for j in range(16):
            a = tau*j/16
            c = tone(IVORY, .32 + .36*max(0, -sin(a)) + .15*cos(8*a) - max(0, z)*1.35)
            ring.append((point(w*cos(a), d*sin(a)+offset, z), c))
        rows.append(ring)
    kit.painted_loft(bm, rows)
    for i in (-1, 0, 1):
        for glow, width in ((False, .014), (True, .0075)):
            rows = []
            for k, r in ((-1,.07),(-.46,.83),(.43,1),(1,.06)):
                z = .005 + k*(.054 - .011*abs(i))*(.78 if glow else 1)
                x = i*(.037 + k*.007)
                y = -.086 + .009*abs(i) - (.004 if glow else 0.)
                rows.append([(point(x+width*r*cos(a), y+.008*r*sin(a), z),
                              rgb("d7f734" if glow else "250f26")) for a in (tau*j/8 for j in range(8))])
            kit.painted_loft(bm, rows, int(glow))


def spores(bm, start, length, radius, count=3):
    x, y, z = start
    strand(bm, [start, (x,y,z-length)], [radius*.18,radius*.11], LIME, sides=5)
    for i in range(count):
        bud(bm, (x,y,z-length+i*radius*2.85), (radius, radius, radius*1.15), LIME, mat=2)


def cap(bm, center, dimensions, palette, *, rot=(0,0,0), curl=.17, lean=0., peak=False,
        gills=False, seed=0., ribs=22):
    """Scalloped pileus. Twist the high point and roll the lip back over radial gills."""
    cx, cy, cz = center
    rx, ry, height = dimensions
    turn = kit.body_rotation(*rot)
    rows = []
    # radius, height, lip influence, band
    profile = [( .04,-.36,0,0),(.23,-.29,.08,0),(.47,-.17,.33,0),(.76,-.09,.77,0),
               (.94,-.065,.98,0),(.99,-.04,1,1),(1,.028,1,2),(.978,.077,.985,3),(.94,.15,.968,4)]
    if peak:
        profile += [(.815,.25,.82,4),(.587,.379,.60,4),(.36,.56,.32,4),(.215,.79,.12,4),
                    (.135,.934,.05,4),(.066,.991,.01,4),(.018,1.,0,4)]
    else:
        profile += [(.84,.40,.85,4),(.64,.70,.57,4),(.38,.917,.26,4),(.16,.991,.1,4),(.019,1.,0,4)]
    n = ribs*2
    for k, (r, h, wave, band) in enumerate(profile):
        row = []
        for j in range(n):
            a = tau*j/n
            f = a + seed
            flute = .066*cos(4*f) + .034*sin(7*f+.34) + .021*cos(11*f+seed)
            edge = .48*sin(3*f+.48) + .24*sin(5*f-.1) + .16*cos(8*f+1.2)
            # The front arches above the face. The opposing lip dips down over the spine.
            z = h*height + wave*rx*curl*(edge - .7*sin(a) - .36*cos(2*a))
            radial = r*(1+flute*wave+.029*sin(12*f+h)+.012*cos(18*f+h*2.3)*wave)
            if peak:
                z -= .031*wave*max(0, cos(9*f+.24))**3
            if band == 0:
                z += (j%2-.5)*.077*rx*sin(pi*r)
            x = rx*(radial*cos(a)+lean*max(h,0)**1.7)
            y = ry*(radial*sin(a) + (.57 if peak else .07)*max(0,h)**1.55)
            if band == 0:
                c = tone(LIME if gills else palette, (.18+.65*(j%2)+.13*sin(3*f))*(1-.25*r))
            elif band in (1, 2):
                c = tone(GOLD if sin(7*f+.33)+cos(13*f)>.64 else palette, .25+.41*(band-1)+.16*sin(4*f))
            else:
                value = .4 + .14*h + .18*cos(3*f+h) + .18*sin(11*f+h) + .103*sin(k*7+j*11)
                value -= .14*max(0,cos(18*f+h*2.3))**3
                if band == 3 and sin(7*f+.3)+cos(13*f) > 1.05:
                    c = tone(GOLD, .73)
                else:
                    c = tone(palette, value)
            row.append((Vector((cx,cy,cz)) + turn @ Vector((x,y,z)), c))
        rows.append(row)
    faces = kit.painted_loft(bm, rows)
    if gills:
        for f in faces[:4*n]:
            f.material_index = 2
        faces[-2].material_index = 2


def claw(bm, wrist, s, size, palette=VIOLET):
    """Spread the three fingers, with a shorter thumb on the inside of the palm."""
    def at(x, y, z):
        return Vector(wrist) + size*Vector((s*x,y,z))
    bud(bm, at(0,-.057,-.047), (.087*size,.092*size,.056*size), palette, roll=-12*s)
    for j in (-1, 0, 1, 2):
        x, y = (j*.093,-.208+abs(j)*.038) if j!=2 else (-.128,-.058)
        z = -.117 + .022*(j==2) - .016*(j==0)
        knuckle = at(x*.83,y*.8,z+.04)
        tip = at(x,y,z)
        strand(bm, [at(0,0,0), at(x*.65,y*.49,-.043), knuckle, tip],
               [size*r for r in (.019,.033,.026,.021)], palette, sides=7)
        strand(bm, [tip, at(x*1.12,y-.025,z-.027), at(x*1.15,y-.046,z-.071), at(x*.94,y-.039,z-.107)],
               [size*r for r in (.021,.025,.016,.001)], IVORY, sides=7)


def toes(bm, ankle, s, size, palette=ROOT, heavy=False):
    x,y,z = ankle
    def at(dx,dy,h):
        return (x + s*dx*size, y + dy*size, max(0,h*size))
    bud(bm, at(0,.006,.06), (.082*size,.098*size,.061*size), palette)
    for i in (-1.5,-.5,.5,1.5,2.5):
        a, b = (.116,.093) if i>2 else (.071*i, -.244 + .035*abs(i))
        w = (.047 if heavy else .033)*size
        path = [ankle, at(.36*a,.25*b,.084), at(.74*a,.68*b,.057), at(a,b,.026), at(1.09*a,1.14*b,.011)]
        strand(bm, path, [w*.6,w*1.16,w,w*.79,w*.12], palette, sides=8)
        strand(bm, [at(.91*a,.89*b,.034), at(a,b,.028), at(1.11*a,1.16*b,.013)],
               [w*.37,w*.68,w*.16], HAZE if heavy else IVORY, sides=7)
    # Plant the pads on a common plane, including the two outer toes.
    for v in bm.verts:
        v.co.z = max(v.co.z, 0.)


def landmarks(skeleton, side, names):
    return [Vector(skeleton[name+"_"+side][0]) for name in names.split()]


def sinews(bm, start, end, radius, palette, twist, width=1.):
    delta = end-start
    path = [start + t*delta for t in (-.08,.12,.36,.62,.88,1.08)]
    root_bundle(bm, path, [radius*x for x in (.54,.91,1.,.77,.59,.35*width)], palette, twist=twist)


def limb(bm, skeleton, side, s, arms, widths, palettes):
    a,b,c = landmarks(skeleton, side, "UpperArm Forearm Hand" if arms else "Thigh Shin Foot")
    sinews(bm, a, b, widths[0], palettes[0], 1.92*s)
    sinews(bm, b, c, widths[1], palettes[1], -1.81*s)
    bud(bm, b, (widths[0]*.67,)*3, palettes[0][0])
    outer = Vector((s*widths[0]*.74,0,0))
    for j in (-1,1):
        hood = outer + Vector((0, j*widths[0]*.38, .0))
        strand(bm, [a.lerp(b,.51)+hood*.55, a.lerp(b,.86)+hood, b+hood,
                    b.lerp(c,.245)+hood*.8, b.lerp(c,.47)+hood*.68],
               [r*widths[0] for r in (.05,.35,.29,.18,.028)], palettes[1][j], twist=s)


RIG = rig(
    [(0,.07,.499),(0,.019,.589),(0,-.112,.703),(0,-.223,.805),(0,-.36,.882),(0,-.384,1.095)],
    [(.191,-.163,.786),(.36,-.039,.528),(.38,-.441,.332),(.38,-.522,.263)],
    [(.128,.075,.509),(.222,-.174,.309),(.245,.109,.101),(.245,-.073,.028)],
    [(-.281,-.54,.939),(-.281,-.54,.899),(-.281,-.54,.842),(-.281,-.54,.765)], (0,.10,.778))
# The spore strand hangs from the head instead of the torso.
RIG["Cape_01"] = (*RIG["Cape_01"][:2], "Head", False, True)
STUDIO = studio(1.47, 1.62, -.327)


def skull(bm):
    mask(bm, (0,-.56,.88), 1.046, -18)
    cap(bm, (0,-.314,.963), (.401,.318,.508), WINE, rot=(-9,-7,-11), curl=.193,
        lean=.367, peak=True, gills=True, seed=.46)
    for i in range(6):
        a = tau*i/6
        strand(bm, [(.126*cos(a),-.372+.096*sin(a),1.029),
                    (.16*cos(a),-.357+.121*sin(a),.895),
                    (.11*cos(a),-.276+.154*sin(a),.78-(i%2)*.046)],
               [.049,.039,.007], PLUM if i%2 else HAZE)


def tassel(bm):
    spores(bm, (-.287,-.54,.991), .216, .023, 2)
    spores(bm, (-.227,-.556,.965), .141, .016, 2)


def trunk(bm):
    root_bundle(bm, [(0,.12,.43),(0,.06,.537),(0,-.033,.599),(0,-.08,.694),(0,-.148,.771),
                     (0,-.227,.803),(0,-.36,.857)],
                [.095,.144,.136,.156,.189,.138,.103], (INK,VIOLET,HAZE), ropes=6, twist=1.68)
    for s in (-1,1):
        strand(bm, [(s*.185,-.135,.812),(s*.18,-.227,.785),(s*.109,-.296,.71),
                    (s*.043,-.234,.615),(-s*.113,-.084,.544)], [.021,.055,.054,.036,.006], HAZE)
        cap(bm, (s*.172,-.093,.843), (.14,.152,.079), LILAC, rot=(0,18,s*37), ribs=10, seed=s)
    for i in range(3):
        cap(bm, (0,.008+i*.101,.866-i*.098), (.169-i*.025,.16-i*.014,.088), PLUM,
            rot=(0,21,7*(-1)**i), ribs=11, seed=i*.87)


def build(kit, mats):
    model = Colony(mats)
    model.part("Stalk", kit.fitted_torso(RIG), trunk)
    model.part("Inkcap", "head", skull)
    model.part("Lanterns", "bone:Cape_01", tassel)
    weights = kit.fitted_limbs(RIG)
    for side, s in kit.mirror_sides():
        model.part("Arm_"+side, weights["Arm_"+side], limb, RIG,side,s,True,(.073,.077),
                   ((INK,VIOLET,HAZE),(VIOLET,HAZE,IVORY)))
        model.part("Claws_"+side, "hand_"+side, claw, RIG["Hand_"+side][0], s, 1.)
        model.part("Leg_"+side, weights["Leg_"+side], limb, RIG,side,s,False,(.108,.068),
                   ((INK,VIOLET,HAZE),(ROOT,HAZE,VIOLET)))
        model.part("Roots_"+side, "foot_"+side, toes, RIG["Foot_"+side][0], s, .932)
    return model.finish(.102, {"Mycelium": ["Stalk", "Leg_L", "Leg_R", "Roots_L", "Roots_R",
                                          "Arm_L", "Arm_R", "Claws_L", "Claws_R"]})


def bracket(bm, stem, crest, radii, palette, *, gills=False, skew=0., seed=0., ribs=21, facing=0.):
    """Open oyster fan. The fluted underside grows into a thick rolled lip and vaulted top."""
    root, peak = Vector(stem), Vector(crest)
    wide, deep, drop = radii
    orient = kit.body_rotation(facing)
    n = 2*ribs
    rows = []
    # Push the lower surface out gradually, then turn it around the lip.
    profile = ((.018,.11,-.06),(.26,.207,-.078),(.52,.304,-.081),(.754,.477,-.073),
               (.896,.675,-.064),(.967,.869,-.056),(1.,.954,-.041),(1.,1.,-.024),
               (1.,1.006,.019),(1.,.978,.061),(1.,.89,.139),(1.,.723,.231),
               (1.,.537,.32),(1.,.291,.371),(1.,.024,.39))
    for k, (t, r, d) in enumerate(profile):
        row = []
        for j in range(n):
            a = tau*j/n
            u, v = cos(a), sin(a)
            f = a + seed
            edge = .034*sin(5*f+.23) + .021*cos(8*f+.5*t) + .016*cos(11*f)
            flute = (-1 if j%2 else 1)*(.066 if k<6 else .015)
            ripple = .078*sin(3*f) + .045*cos(6*f+.41) + .019*sin(10*f+d)
            radial = r*(1+edge+flute)
            x = wide*u*radial
            y = deep*v*radial
            z = (d*wide + r*(ripple*wide + skew*u) - drop*(r*u)**2)
            if k<6:
                z -= flute*wide*.42*t
            p = root.lerp(peak, t) + orient @ Vector((x,y,z))
            if k<7:
                light = .27 + .55*(j%2) + .084*cos(5*f) + .11*sin(2*f)
                c = tone(LIME if gills else palette, light*(.65+.35*sin(pi*t)))
                base = tone(HAZE, .28+.21*(j%2))
                c = base.lerp(c, min(1,t*1.77))
            elif k==7:
                c = tone(PLUM,.125+.19*abs(u))
            else:
                accent = sin(8*f) + .62*cos(15*f-.24) + .45*sin(k+j*.34)
                if k<=9 and accent > (.25 if k==8 else .93):
                    c = tone(GOLD, .68+.15*cos(3*f))
                else:
                    c = tone(palette, .38+.14*cos(3*f)+.15*sin(7*f)+.084*sin(11*j+5*k)+.12*(k==9))
            row.append((p, c))
        rows.append(row)
    faces = kit.painted_loft(bm, rows)
    if gills:
        for f in faces[2*n:5*n]:
            f.material_index = 2


class ChoirMotion(kit.HeroMotion):
    """Fit the heroes' trunk performances to the colony. Arm controls specify wrists in metres."""

    def __init__(self, poser, donor, *, extra=()):
        source = Path(__file__).resolve().parents[1] / donor / "refs" / "motion.csv"
        super().__init__(poser, source, extra=extra, foot_mesh="Roots")

    def arms(self, p, m, right, left):
        for side, control in (("R", right), ("L", left)):
            x, y, z, yaw, pitch, roll = control
            hand = kit.body_rotation(yaw, pitch, roll)
            grip = Vector((x,y,z)) - hand @ self.grips[side]
            raised = kit.ease(.63,1.25,z / p.bones["UpperArm_"+side].head_local.z)
            pole = (-1. if side=="R" else 1., .89-.69*raised, -.03-.87*raised)
            self.reach(p, m, side, grip, hand, pole=pole, softness=.052)

    def secondary(self, poses, clip, looping):
        # Let the pendant spores fall under gravity as the hood tilts.
        self.trail(poses, "Cape_01", "Head", 3, 24., looping, 13. if clip=="Run" else 0)
        for t,p in enumerate(poses):
            sway = 4*sin(tau*t/(len(poses)-1))
            p.rotations["Cape_01"] = p.rotations["Cape_01"] @ kit.body_rotation(0,8,sway)

    def breathe(self, ready, frames, amount, turn):
        root, body, right, left, cloak, feet = ready
        def idle(t):
            a = tau*t/frames
            pulse = .5*(1.-cos(2*a))
            glance = kit.ease(.17,.31,t/frames)*kit.ease(.66,.47,t/frames)
            def hand(target, sign):
                x,y,z,yaw,pitch,roll = target
                return (x+amount*.41*sin(a),y+sign*amount*sin(a),z+amount*pulse,
                        yaw+3*sin(2*a),pitch+4*pulse,roll+2*sin(a))
            hip,yaw,lean,bank,look,nod = body
            return ((root[0]+amount*.56*sin(a), root[1], root[2]-.5*amount*pulse),
                    (hip, yaw+2*sin(a),lean+1.4*pulse,bank-2*sin(a),look+turn*glance,nod-3*pulse),
                    hand(right,1),hand(left,-1),cloak,feet)
        self.bake("Idle",frames,idle,period=frames)

    def reaction(self, ready, amount, duration):
        root, body, right, left, cloak, feet = ready
        def lift(control, sign):
            x,y,z,yaw,pitch,roll = control
            return (x+amount*sign,y+amount*.57,z+1.26*amount,yaw,pitch-11,roll)
        recoil = ((root[0]-.43*amount, root[1]+.84*amount, root[2]-.34*amount),
                  tuple(x+y for x,y in zip(body,(-4,-11,-14,-7,13,-21))),
                  lift(right,-1),lift(left,1),(7,11,7,4),feet)
        self.action("Hit",[(0,ready),(4,recoil),(duration,ready)])


IMPACT_SECONDS = {"Attack_Slash": 8/30}
LOCOMOTION_AFTER_SECONDS = {"Attack_Slash": 12/30}
RUN_UNDER_ACTIONS = {"cape_lift_degrees": 0.}
FEET = (-.257,-.124,.101,-11,0, .249,.264,.101,19,0)
READY = ((0,0,-.028), (6,10,1,-3,-5,-2), (-.421,-.688,.278,6,1,3),
         (.479,-.383,.417,-8,-7,9),(0,0,0,0),FEET)


def run(frame):
    # Keep the heroes' planted travel per frame. Offset the ankles under the
    # low hips and reduce the lift so the knee clears the belly on the return.
    angle,root,feet = kit.running_stride(frame,width=.177,lift=.48,toe=10)
    feet = tuple(v+.059 if i in (1,6) else v for i,v in enumerate(feet))
    swing = cos(angle+.14)
    return ((root[0],root[1],root[2]*.78+.03), (0,4,9,0,0,-3),
            (-.39,-.404+.34*swing,.397+.139*swing,-8,-6+16*swing,-3),
            (.39,-.404-.34*swing,.397-.139*swing,8,-6-16*swing,3),
            (0,0,0,0),feet)


def animate(P):
    motion=ChoirMotion(P,"assassin")
    motion.knee_spread=.7
    motion.breathe(READY,72,.036,17)
    motion.bake("Run",18,run,period=18)
    # Coil, spring off the rear toes and hook once from below. Return with the talons down.
    crouch = ((-.045,.069,-.086),(-11,-36,5,-6,-4,-8),
              (-.658,-.103,.368,-43,4,-16),(.28,-.754,.402,-12,-17,8),(0,0,0,0),FEET)
    spring = ((-.038,-.063,-.04),(2,-1,11,1,-2,-9),
              (-.438,-.674,.493,-12,-16,-4),(.39,-.425,.474,8,-18,6),(0,0,0,0),
              (-.229,-.278,.19,-8,-11,.249,.263,.101,19,0))
    step = (-.186,-.422,.101,-4,0,.248,.131,.169,16,24)
    contact = ((-.014,-.206,-.04),(21,32,16,7,0,-9),
               (-.014,-1.217,.671,13,-37,11),(.573,-.015,.524,41,-18,7),(0,0,0,0),step)
    follow = ((.042,-.183,-.057),(22,43,12,12,5,-9),
              (.287,-.796,.866,56,-24,12),(.574,.128,.523,32,9,8),(0,0,0,0),step)
    settle = ((.032,-.081,-.08),(12,23,8,5,-3,3),
              (-.167,-.632,.379,22,4,-2),(.45,-.237,.307,7,3,9),(0,0,0,0),
              (-.268,-.271,.189,-3,-11,.251,.234,.101,17,0))
    motion.action("Attack_Slash",[(0,READY),(4,crouch),(6,spring),(8,contact),(11,follow),(16,settle),(23,READY)])
    motion.reaction(READY,.074,14)
    wilt = ((.053,.098,-.177),(-7,-18,-16,11,16,-21),
            (-.526,-.196,.541,-16,-16,-19),(.552,-.174,.525,21,-7,8),(0,0,0,0),FEET)
    down = ((-.043,-.142,-.335),(-11,11,35,-18,-8,26),
            (-.439,-.772,.175,13,-22,15),(.438,-.709,.158,-4,-27,-14),(0,0,0,0),
            (-.282,.204,.169,7,25,.24,.397,.161,18,22))
    motion.action("Death",[(0,READY),(8,wilt),(21,down),(36,down)])
