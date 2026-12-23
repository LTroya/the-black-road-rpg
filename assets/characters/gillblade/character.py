"""Gillblade. A crescent grown over the right wrist, split oyster fans and a fibrous train."""

from math import cos, pi, sin, tau

from mathutils import Vector

import brkit as kit

base = kit.character_spec("cap_stalker")
NAME = "gillblade"
materials = base.materials
RIG = base.rig(
    [(0,.027,.996),(0,.006,1.082),(0,-.025,1.229),(0,-.058,1.42),
     (0,-.116,1.529),(0,-.127,1.746)],
    [(.195,-.018,1.397),(.469,.03,1.173),(.719,-.158,1.077),(.783,-.192,1.041)],
    [(.121,.035,.982),(.337,-.112,.566),(.498,.038,.112),(.545,-.142,.038)],
    [(0,.126,1.045),(0,.231,.762),(0,.326,.502),(0,.505,.139)], (0,.158,1.34))
for side, s in kit.mirror_sides():
    RIG["Fan_"+side] = ((s*.053,.026,1.487),(s*.377,.021,1.984),"Chest",False,False)
RIG["Pearls"] = ((.56,-.08,1.91),(.56,-.08,1.578),"Fan_L",False,False)
kit.hem_rig(RIG,.279)
STUDIO = base.studio(2.2, 2.32)


def face(bm):
    base.mask(bm, (0,-.182,1.633), .991, -13)
    for s in (-1,1):
        base.strand(bm, [(s*.052,-.178,1.62),(s*.091,-.144,1.718),
                         (s*.086,-.106,1.755),(s*.048,-.08,1.83)],
                    [.014,.031,.022,.001], base.LILAC)


def fan(bm, s):
    light = s>0
    h = .062 if light else -.039
    base.bracket(bm, (s*.076,.061,1.452), (s*.383,.06,2.012+h),
                 (.34,.243,.23), base.LILAC, gills=light, skew=.055*s, seed=.87*s, facing=s*13)
    base.bracket(bm, (s*.096,.024,1.421), (s*.408,.093,1.71+h*.7),
                 (.288,.187,.164), base.PLUM if not light else base.LILAC, skew=-.019*s,
                 seed=2.1*s, gills=light, ribs=16, facing=s*27)
    base.bracket(bm, (s*.081,.134,1.55), (s*.217,.244,1.929+h),
                 (.207,.186,.122), base.WINE, skew=-s*.061, seed=s, ribs=13)
    for j in range(3):
        x = .15+.064*j
        base.strand(bm, [(s*.087,.071,1.456),(s*(x*.86),.124,1.515),
                         (s*x,.185,1.696),(s*(x+.163),.214,1.8)],
                    [.023,.036,.021,.005], base.HAZE if j!=1 else base.PLUM, sides=6)


def necklace(bm):
    base.spores(bm, (.56,-.08,1.922), .397, .026, 3)


def bodice(bm):
    base.root_bundle(bm, [(0,.031,.911),(0,.027,1.002),(0,.017,1.116),(0,-.01,1.217),
                          (0,-.018,1.324),(0,-.036,1.391),(0,-.074,1.486),(0,-.125,1.608)],
                     [.104,.145,.109,.105,.144,.143,.071,.056],
                     (base.INK,base.PLUM,base.HAZE), ropes=7, twist=-1.46)
    for s in (-1,1):
        base.bud(bm, (s*.187,-.019,1.395), (.109,.113,.087), base.PLUM)
        base.cap(bm, (s*.189,-.027,1.437), (.155,.137,.096), base.PLUM, rot=(0,18,s*32),
                 seed=s, ribs=11)
        base.strand(bm, [(s*.205,-.069,1.439),(s*.132,-.13,1.415),(s*.08,-.166,1.352),
                         (s*.051,-.159,1.273),(s*.034,-.094,1.155)],
                    [.03,.041,.049,.046,.002], base.PLUM, depth=.46)
        base.strand(bm, [(s*.071,-.043,1.45),(s*.11,.048,1.348),(s*.095,.12,1.268),
                         (s*.04,.145,1.2),(-s*.102,.112,1.072)],
                    [.005,.039,.047,.034,.004], base.IVORY, depth=.61)
        for j in range(3):
            d = .026*j + .02*s
            base.strand(bm, [(s*.116,.04,.979+d), (s*.144,-.061,1.064+d),
                             (s*.099,-.133,1.112+d),(-s*.029,-.166-s*.011,1.188+d),
                             (-s*.123,-.157,1.267+d),(-s*.154,-.082,1.379+d)],
                        [.005,.023,.031,.024,.024,.004], base.IVORY if j==0 else base.HAZE, sides=7)


def petal(bm, angle, spread, drop, width, color, twist, split):
    """Long narrow petals with a raised midrib, a turned-over edge and broken tips."""
    rows = []
    for h, w in ((0,.22),(.105,.82),(.23,1.),(.41,.95),(.57,.78),(.63,.82),
                 (.76,.58),(.85,.43),(.945,.19),(1.,.014)):
        row = []
        a = angle + twist*(1-cos(pi*h))*.5
        r = .109 + spread*(h**.71) + .046*sin(tau*h)
        for i, (u,v) in enumerate(((-1,0),(-.86,.52),(-.55,.29),(0,1),(.58,.32),(.87,.6),(1,0),
                                    (.58,-.48),(0,-.51),(-.7,-.57))):
            notch = split and .565<h<.59 and u<-.6
            x = width*w*(u + (.23 if notch else 0))
            y = r + width*w*(.22*v+.13*u*u) + (.025*sin(h*4+a) if h>.15 else 0)
            z = 1.076-drop*h-.048*u*sin(h*pi)
            value = (.83,.78,.48,.65,.48,.77,.48,.33,.38,.24)[i] + .104*sin(5*a+h*12+i)
            if h<.106:
                value -= .18
            row.append((Vector((x*cos(a)+y*sin(a), .012-y*cos(a)+.194*h*h, z)), base.tone(color,value)))
        rows.append(row)
    kit.painted_loft(bm, rows)


def train(bm):
    for i in range(10):
        a = tau*i/10
        length = .74+.151*cos(5*a)-.065*sin(3*a)
        petal(bm,a,.314+.181*sin(a)**2,length,.125,base.PLUM if i%2 else base.WINE,-.6,i%3)
    for i in range(7):
        a = tau*i/7+.19
        petal(bm,a,.429+.211*sin(a)**2,.744+.196*cos(3*a),.102,
              base.IVORY if i%3!=1 else base.HAZE,-.54,True)


def sickle(bm):
    """The bevel runs continuously from the heel to the tip of the outside edge."""
    wrist = Vector(RIG["Hand_R"][0])
    profile = [(.01,-.174,.002),(-.049,-.106,.055),(-.133,-.036,.093),(-.222,.061,.083),
               (-.285,.171,.071),(-.316,.28,.064),(-.308,.398,.055),(-.28,.483,.042),
               (-.209,.585,.026),(-.121,.672,.002)]
    rows = []
    for j,(x,z,w) in enumerate(profile):
        a, b = profile[max(0,j-1)], profile[min(len(profile)-1,j+1)]
        out = Vector((a[1]-b[1],0,b[0]-a[0])).normalized()
        center = wrist + Vector((x,-.063-.023*sin(j*.74),z))
        row = []
        for i,(t,d) in enumerate(((1,0),(.78,-.28),(.095,-.49),(-.37,-.352),(-.83,-.27),
                                   (-1,0),(-.71,.39),(.04,.45),(.78,.27))):
            point = center + w*(out*t+Vector((0,d,0)))
            color = base.tone(base.IVORY,(1.,.89,.716,.58,.43,.27,.49,.63,.91)[i]+.07*cos(4*j+i))
            if j<7 and t<.54:
                color = color.lerp(base.tone(base.WINE,.38+.11*cos(j+i)), max(0,1.-.182*j)*(.63-.46*t))
            row.append((point,color))
        rows.append(row)
        if 1<=j<=5:
            p = center-out*w*.74
            base.strand(bm,[p, p-out*w*.27+Vector((0,0,.047)), p-out*w*.4+Vector((0,0,.074))],
                        [.018,.014,.001],base.PLUM,sides=5)
    kit.painted_loft(bm,rows)
    base.bud(bm,wrist,(.092,.071,.085),base.PLUM)
    for i in range(3):
        base.strand(bm, [wrist+Vector((.074,-.014,i*.041)), wrist+Vector((-.012,-.084,.025-i*.049)),
                         wrist+Vector((-.12,-.068,.104-i*.051)), wrist+Vector((-.22,-.031,.133-i*.039))],
                    [.012,.032,.019,.003], base.IVORY if i==0 else base.WINE, sides=7)


def build(kit, mats):
    model = base.Colony(mats)
    model.part("Bodice",kit.fitted_torso(RIG),bodice)
    model.part("Mask","head",face)
    model.part("Veil",kit.robe_weights(RIG,.279),train)
    model.part("Sickle","hand_R",sickle)
    model.part("Claw","hand_L",base.claw,RIG["Hand_L"][0],1,.812,base.PLUM)
    model.part("Lanterns","bone:Pearls",necklace)
    weights = kit.fitted_limbs(RIG)
    for side,s in kit.mirror_sides():
        model.part("Fan_"+side, "bone:Fan_"+side,fan,s)
        model.part("Arm_"+side,weights["Arm_"+side],base.limb,RIG,side,s,True,(.065,.058),
                   ((base.PLUM,base.HAZE,base.WINE),(base.PLUM,base.IVORY,base.HAZE)))
        model.part("Leg_"+side,weights["Leg_"+side],base.limb,RIG,side,s,False,(.123,.068),
                   ((base.INK,base.PLUM,base.HAZE),(base.PLUM,base.HAZE,base.IVORY)))
        model.part("Roots_"+side,"foot_"+side,base.toes,RIG["Foot_"+side][0],s,1.,base.HAZE)
    return model.finish(.128, {"Stem": ["Bodice","Leg_L","Leg_R","Roots_L","Roots_R","Arm_L","Arm_R","Claw"],
                               "Fans": ["Fan_L","Fan_R","Lanterns"]})


IMPACT_SECONDS = {"Attack_Slash": 9/30}
LOCOMOTION_AFTER_SECONDS = {"Attack_Slash": 14/30}
RUN_UNDER_ACTIONS = {"cape_lift_degrees": 8.}
FEET = (-.471,-.212,.112,-12,0,.499,.163,.112,12,0)
READY = ((.018,-.016,-.044),(8,16,2,-5,-5,-7),(-.695,-.336,1.095,14,2,-5),
         (.521,-.162,.968,26,-6,-8),(4,9,16,7),FEET)


class Duelist(base.ChoirMotion):
    def secondary(self, poses, clip, looping):
        for i,p in enumerate(poses):
            kit.follow_hem(p,tau*i/(len(poses)-1),clip=="Run")
        for side,s in kit.mirror_sides():
            key = "Fan_"+side
            self.trail(poses,key,"Chest",2,13.,looping,10. if clip=="Run" else 0.)
            for i,p in enumerate(poses):
                settle = 3*sin(tau*i/(len(poses)-1))
                flare = 12*kit.ease(0,6,i)*kit.ease(17,9,i) if clip=="Attack_Slash" else 0.
                fold = 24*kit.ease(8,34,i) if clip=="Death" else 0.
                p.rotations[key] = p.rotations[key] @ kit.body_rotation(0,settle,s*(flare-fold))
        self.trail(poses,"Pearls","Fan_L",3,29.,looping,18. if clip=="Run" else 0.)


def run(frame):
    a, root, feet = kit.running_stride(frame,width=.179,lift=.975,toe=10)
    step=cos(a+.27)
    return ((root[0],root[1],root[2]-.028),(0,1,17,0,0,1),
            (-.578-.037*step,-.166+.285*step,1.144+.094*step,-17+step*4,17-14*step,-11),
            (.377,-.207-.344*step,1.043+.181*step,29,-26+12*step,-10),
            (16,26,47,8*step),feet)


def animate(P):
    motion=Duelist(P,"assassin",extra=("Fan_R","Fan_L","Pearls",*kit.HEM))
    motion.breathe(READY,72,.039,-19)
    motion.bake("Run",18,run,period=18)
    # Sweep the leading edge from high right to low left. Retract the point under the elbow.
    raised= ((-.042,.062,-.115),(-19,-42,-4,-11,-9,-4),
             (-.75,.28,1.531,-28,-29,12),(.095,-.746,1.128,17,-31,-7),(5,14,21,-13),FEET)
    takeoff = (-.401,-.333,.183,-7,-9,.46,.157,.112,15,0)
    rush = (-.299,-.504,.112,-6,0,.373,.064,.182,11,22)
    cut = ((-.053,-.069,-.162),(-7,-11,9,-5,-3,-8),
           (-.68,-.488,1.54,-24,26,6),(.262,-.651,1.223,17,-14,-7),(8,15,19,-8),takeoff)
    hit = ((-.019,-.249,-.138),(25,37,19,6,6,2),
           (-.084,-1.084,1.052,7,79,8),(.642,.072,1.052,39,-8,3),(19,32,39,8),rush)
    sweep = ((.022,-.193,-.17),(26,53,21,13,4,6),
             (.38,-.773,.884,64,107,-9),(.61,.15,1.24,72,5,18),(23,31,38,9),rush)
    recover = ((.035,-.068,-.128),(11,28,12,3,-5,3),
               (-.372,-.619,.787,11,68,-42),(.638,-.199,1.042,32,-28,4),(10,22,31,-6),takeoff)
    motion.action("Attack_Slash",[(0,READY),(4,raised),(7,cut),(9,hit),(12,sweep),(17,recover),(25,READY)])
    motion.reaction(READY,.09,14)
    fall = ((-.04,.027,-.224),(-7,-16,-21,12,13,-16),
            (-.536,.347,1.136,-57,-19,-22),(.62,.081,1.165,18,8,0),(11,18,24,12),FEET)
    kneel = ((.113,.117,-.579),(13,18,14,-16,-2,19),
             (-.583,-.434,.394,-14,37,-27),(.491,-.241,.392,38,-12,19),(38,44,53,11),
             (-.333,.291,.265,-7,52,.464,.456,.269,12,48))
    down = ((.17,.036,-.692),(14,27,58,22,1,49),
            (-.229,-.658,.224,-31,67,-17),(.566,-.482,.159,38,-28,13),(59,69,68,20),
            (-.264,.397,.234,-14,56,.478,.545,.237,23,55))
    motion.action("Death",[(0,READY),(9,fall),(22,kneel),(34,down),(47,down)])
