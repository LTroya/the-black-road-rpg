"""Cathedral Morel. A branching mycelial golem with a moving canopy and a heart full of spores."""

from math import cos, sin, tau

from mathutils import Vector

import brkit as kit

base = kit.character_spec("cap_stalker")
NAME = "cathedral_morel"
materials = base.materials
RIG = base.rig(
    [(0,.089,.983),(0,.058,1.166),(0,.021,1.39),(0,-.072,1.756),
     (0,-.396,1.792),(0,-.437,2.114)],
    [(.694,.042,1.804),(1.142,.091,1.336),(1.134,-.375,.657),(1.15,-.502,.436)],
    [(.307,.069,.968),(.601,-.268,.621),(.562,.016,.205),(.606,-.307,.033)],
    [(0,-.295,1.128),(0,-.38,.949),(0,-.442,.743),(0,-.432,.562)], (0,.547,1.986))
RIG["Cape_01"] = (*RIG["Cape_01"][:2], "Pelvis", False, True)
RIG["Vault"] = ((0,.197,1.88),(0,.34,2.52),"Chest",False,True)
RIG["Stone"] = ((0,0,1.396),(0,-.16,1.396),"Root",False,False)
for side, s in kit.mirror_sides():
    RIG["Fan_"+side] = ((s*.47,.196,1.71),(s*.956,.175,2.223),"Chest",False,True)
    RIG["Fingers_"+side] = ((s*1.151,-.522,.414),(s*1.168,-.532,.157),"Hand_"+side,False,True)
STUDIO = {**base.studio(3.15, 3.51, -.09), "plinth_radius": 1.65}
SKIN = {"cape": (1.20,.94,.742)}
TENDON = ("342031","825f54","c09b7b")
GRAIN = ("572f47","b18a75","ecceab")
WOOD = ("2f1e2c","644443","987362")


def hood(bm):
    base.mask(bm,(0,-.691,1.855),1.397,-14)
    for s in (-1,1):
        base.strand(bm,[(s*.123,-.403,1.682),(s*.224,-.505,1.858),(s*.166,-.559,2.05),
                        (s*.024,-.546,2.24)],[.045,.092,.084,.022],base.INK)
        base.strand(bm,[(s*.524,-.289,1.729),(s*.294,-.475,1.784),(s*.236,-.487,1.972),
                        (s*.12,-.523,2.139)],[.017,.082,.044,.008],GRAIN)
    base.cap(bm, (0,-.412,2.014),(.68,.554,.293),base.PLUM,
             rot=(-5,-8,6),curl=.359,lean=.16,ribs=27,seed=.27)


def vault(bm):
    # Large fan against the sky, smaller shelves cascading down its far side.
    base.bracket(bm,(-.129,.112,1.691),(-.182,.169,2.813),(.735,.624,.329),base.PLUM,
                 gills=True,seed=-1.21,ribs=27,skew=-.076)
    base.bracket(bm,(.145,-.044,1.797),(.426,-.075,2.518),(.601,.508,.273),base.LILAC,
                 gills=True,seed=.41,ribs=23,skew=-.089)
    base.bracket(bm,(.021,.33,1.916),(.245,.502,2.852),(.329,.328,.143),base.LILAC,
                 seed=.4,ribs=15,skew=-.083)
    for i in range(3):
        base.cap(bm,(.157*(-1)**i,.588-i*.033,2.301-i*.235),
                 (.588-i*.074,.461-i*.033,.24-i*.042),base.LILAC if i!=1 else base.PLUM,
                 seed=i+.1,rot=(0,17,i*9-14),ribs=15)
    for s in (-1,1):
        base.root_bundle(bm,[(s*.113,.286,1.504),(s*.27,.463,1.745),
                            (s*.29,.522,2.026),(s*.13,.513,2.476)],
                         [.065,.173,.119,.086],(WOOD,TENDON,GRAIN),twist=s*1.53)


def fan(bm,s):
    base.bracket(bm,(s*.471,.013,1.613),(s*.979,.108,2.097+s*.071),
                 (.467,.452,.19),base.LILAC,gills=True,skew=-s*.075,ribs=20,seed=.31*s,facing=s*17)
    base.bracket(bm,(s*.329,.164,1.822),(s*.755,.234,2.388-s*.12),
                 (.414,.392,.216),base.PLUM,gills=s<0,skew=-s*.114,ribs=17,seed=.913*s,facing=s*39)
    base.bracket(bm,(s*.34,.394,1.865),(s*.791,.439,2.585+s*.061),
                 (.231,.25,.147),base.LILAC,skew=s*.021,ribs=13,seed=s,facing=s*31)


def trunk(bm):
    base.root_bundle(bm, [(0,.105,.752),(0,.09,.941),(0,.065,1.131),(0,.111,1.438),
                          (0,.08,1.638),(0,.078,1.854),(0,.01,2.09)],
                     [.189,.321,.321,.417,.444,.521,.38],(base.INK,WOOD,TENDON), ropes=8,twist=1.85)
    # A seed cluster shines through the gaps in the interlocking rib cage.
    base.bud(bm,(0,-.334,1.302),(.343,.22,.387),("241528","677014","adc12d"),sides=12)
    for i in range(9):
        a=tau*i/9
        base.bud(bm,(.196*cos(a),-.539+.029*sin(3*a),1.329+.224*sin(a)),
                 (.076,.071,.106),base.LIME,mat=2,roll=i*28)
    base.bud(bm,(0,-.568,1.333),(.106,.093,.132),base.LIME,mat=2)
    for s in (-1,1):
        base.root_bundle(bm,[(s*.117,-.184,.802),(s*.252,-.126,1.124),(s*.37,-.185,1.45),
                            (s*.542,-.091,1.763),(s*.686,.047,1.841)],
                         [.083,.162,.196,.247,.191],(WOOD,TENDON,GRAIN,base.HAZE),ropes=5,twist=s*1.07)
        base.root_bundle(bm, [(-s*.183,-.297,.799),(s*.067,-.475,1.018),(s*.282,-.507,1.248),
                             (s*.371,-.442,1.435),(s*.337,-.391,1.689),(s*.068,-.307,1.966)],
                         [.022,.081,.082,.071,.066,.033],(TENDON,base.IVORY,GRAIN),twist=-s*1.54)
        base.strand(bm, [(-s*.09,-.519,.957),(s*.033,-.635,1.129),(s*.152,-.656,1.307),
                         (s*.231,-.579,1.451),(s*.206,-.516,1.577),(s*.086,-.401,1.789)],
                    [.021,.064,.067,.058,.042,.012],GRAIN,twist=1.94*s)
        for j in range(3):
            base.strand(bm, [(s*.278,-.158,1.329+.109*j),(s*.464,-.18,1.409+.095*j),
                             (s*.576,-.192,1.503+.099*j),(s*.684,-.132,1.634+.081*j),
                             (s*.799,-.016,1.843)],
                        [.014,.078,.074,.053,.004],TENDON if j!=1 else GRAIN)
        base.root_bundle(bm,[(s*.056,.285,.893),(s*.322,.351,1.112),(s*.468,.384,1.47),
                             (s*.358,.439,1.854)],[.031,.103,.139,.08],(TENDON,GRAIN,WOOD),twist=-s)


def roots(bm):
    base.root_bundle(bm,[(-.227,-.392,1.194),(-.058,-.576,1.016),(.071,-.517,.924),
                         (.108,-.452,.743),(.032,-.426,.554)],
                     [.032,.076,.068,.051,.003],(TENDON,GRAIN,base.IVORY),twist=1.42)


def knuckles(bm,s):
    center=Vector(RIG["Hand_"+("L" if s>0 else "R")][0])
    def at(x,y,z):
        return center+Vector((x*s,y,z))
    base.root_bundle(bm,[at(0,.091,.183),at(0,.036,.062),at(.007,-.027,-.084),at(.016,-.085,-.155),
                         at(.018,-.14,-.242)], [.105,.158,.217,.25,.185],(TENDON,GRAIN,GRAIN),
                     ropes=6,twist=-.88*s)
    # Thumb opposes the three main fingers to cradle the stone during the toss.
    base.root_bundle(bm, [at(-.11,0.,-.045),at(-.257,-.053,-.108),at(-.371,-.124,-.154),
                          at(-.407,-.171,-.23),at(-.393,-.236,-.314),at(-.357,-.207,-.352)],
                     [.037,.093,.084,.089,.075,.028], (TENDON,GRAIN,base.IVORY),twist=s)
    base.bud(bm,at(-.401,-.22,-.265),(.052,.059,.083),GRAIN,roll=-s*8)


def fingers(bm,s):
    wrist = Vector(RIG["Hand_"+("L" if s>0 else "R")][0])
    for j in (-1,0,1):
        sign = j*s
        def at(x,y,z):
            return wrist+Vector((s*.014+sign*x,y+.047*abs(j),z+.027*abs(j)))
        base.root_bundle(bm,[at(.109,-.066,-.143),at(.167,-.153,-.23),at(.207,-.246,-.303),
                             at(.229,-.27,-.357),at(.236,-.255,-.419),at(.231,-.221,-.482),
                             at(.207,-.161,-.531),at(.19,-.077,-.537),at(.176,-.037,-.487)],
                         [.045,.093,.105,.111,.106,.094,.09,.081,.025], (TENDON,GRAIN,TENDON),
                         twist=.92*sign)
        base.bud(bm,at(.226,-.292,-.443),(.072,.062,.083),GRAIN,roll=sign*11)


def arm(bm,s,side):
    a,b,c=base.landmarks(RIG,side,"UpperArm Forearm Hand")
    base.root_bundle(bm,[a.lerp(b,-.14),a,a.lerp(b,.24),a.lerp(b,.48),a.lerp(b,.77),b,b.lerp(c,.132)],
                     [.147,.228,.212,.192,.143,.169,.129],(WOOD,TENDON,GRAIN,base.IVORY),ropes=6,twist=-s*2.)
    base.root_bundle(bm,[a.lerp(b,.87),b,b.lerp(c,.21),b.lerp(c,.476),b.lerp(c,.69),c,c.lerp(b,-.146)],
                     [.086,.185,.208,.237,.189,.142,.121],(TENDON,base.IVORY,GRAIN,TENDON),ropes=7,twist=1.89*s)
    for i in range(3):
        d = Vector((.029*i*s,-.123,.074*i))
        base.strand(bm,[a+d,a.lerp(b,.52)+d,b+d,b.lerp(c,.46)+d,c+d*.68],
                    [.059,.076,.08,.051,.012],GRAIN if i!=1 else TENDON,twist=s*1.44)


def cuffs(bm,s,side):
    b,c=base.landmarks(RIG,side,"Forearm Hand")
    for j in range(3 if s<0 else 2):
        t = (.23,.51,.741)[j] if s<0 else (.325,.706)[j]
        radius=(.252,.274,.306)[j]+.042*(s>0)
        p = b.lerp(c,t) + Vector((s*.105,-.103,.088))
        base.bracket(bm,p+Vector((-s*.091,.072,-.23)),p,
                     (radius,radius*.91,radius*.42),base.LILAC if j%2==0 else base.PLUM,
                     seed=s*(.57+j),skew=s*.045,ribs=14,facing=s*33)


def legs(bm,s,side):
    a,b,c=base.landmarks(RIG,side,"Thigh Shin Foot")
    base.root_bundle(bm, [a.lerp(b,-.253),a,a.lerp(b,.416),a.lerp(b,.686),b,b.lerp(c,.173)],
                     [.086,.177,.223,.166,.153,.078],(WOOD,WOOD,TENDON,GRAIN),ropes=5,twist=s*1.65)
    base.root_bundle(bm, [a.lerp(b,.88),b,b.lerp(c,.351),b.lerp(c,.733),c,c.lerp(b,-.16)],
                     [.082,.166,.121,.141,.163,.087],(WOOD,WOOD,TENDON),ropes=6,twist=-s)
    base.bud(bm,b+Vector((s*.035,-.088,.017)),(.139,.123,.146),TENDON)
    base.cap(bm,a+Vector((s*.129,-.014,.119)),(.215,.208,.084),base.PLUM,rot=(0,11,s*34),ribs=12)


def stone(bm):
    rows=[]
    for j,(height,r) in enumerate(((-.336,.179),(-.204,.336),(.074,.396),(.287,.266),(.384,.118))):
        row=[]
        for i in range(9):
            a=tau*i/9-.22*j
            size=r*(1+.079*cos(3*i+j))
            point=Vector((size*cos(a),size*sin(a),1.396+height+.037*cos(i+3*j)))
            row.append((point,base.tone(("21182e","6d5261","dcb980"),.29+.114*j+.13*cos(3*i+j))))
        rows.append(row)
    kit.painted_loft(bm,rows)


def build(kit, mats):
    model = base.Colony(mats)
    model.part("Torso",kit.fitted_torso(RIG),trunk)
    model.part("Hood","head",hood)
    model.part("Canopy","bone:Vault",vault)
    model.part("Tendril","cape",roots)
    model.part("Boulder","bone:Stone",stone,smooth=23)
    weights=kit.fitted_limbs(RIG)
    for side,s in kit.mirror_sides():
        model.part("Fan_"+side,"bone:Fan_"+side,fan,s)
        model.part("Arm_"+side,weights["Arm_"+side],arm,s,side)
        model.part("Cuff_"+side,"forearm_"+side,cuffs,s,side)
        model.part("Palm_"+side,"hand_"+side,knuckles,s)
        model.part("Digits_"+side,"bone:Fingers_"+side,fingers,s)
        model.part("Leg_"+side,weights["Leg_"+side],legs,s,side)
        model.part("Roots_"+side,"foot_"+side,base.toes,RIG["Foot_"+side][0],s,2.13,TENDON,True)
    return model.finish(.23, {
        "Trunk":["Torso","Leg_R","Leg_L","Roots_R","Roots_L","Tendril"],
        "Mantle":["Canopy","Fan_R","Fan_L"],
        "Arms":[part+"_"+side for part in ("Arm","Cuff","Palm","Digits") for side in ("R","L")],
    }, size=2048)


# Times are measured in these clips, not the encounter clock. Earthshatter replays
# Ground_Slam once per warning, including both shorter follow-ups.
IMPACT_SECONDS = {"Attack_Slash": 10/30, "Ground_Slam": 28/30, "Boulder_Toss": 32/30, "Roar": 31/30}
LOCOMOTION_AFTER_SECONDS = {"Attack_Slash": 17/30}
FEET = (-.506,-.126,.205,-8,0, .586,.136,.205,13,0)
READY = ((0,-.023,-.038),(3,6,6,-3,-4,-6),
         (-1.147,-.725,.823,10,-9,-6),(1.247,-.404,.625,-8,-4,3),(-8,-6,-2,0),FEET)


class Morel(base.ChoirMotion):
    knee_spread=.76

    def secondary(self, poses, clip, looping):
        # The upper vault settles behind the shoulders. Telegraph the area roar by
        # drawing the outer fans in, then opening them a beat before the roots erupt.
        self.trail(poses,"Vault","Chest",3,10.,looping)
        cue=IMPACT_SECONDS.get(clip,0)*30
        end=len(poses)-1
        for t,p in enumerate(poses):
            phase=tau*t/end
            pulse=sin(phase*(2 if looping else 1))
            charge=kit.ease(0,cue-7,t)*kit.ease(cue,cue-7,t) if cue else 0.
            hit=kit.ease(cue-5,cue,t)*kit.ease(end,cue+3,t) if cue else 0.
            if clip=="Roar":
                flare=-13*charge + 29*hit
                p.rotations["Vault"] @= kit.body_rotation(0,11*charge-15*hit)
            else:
                flare=3*pulse-7*charge+6*hit
            if clip=="Death":
                flare=-21*kit.ease(12,43,t)
            for side,s in kit.mirror_sides():
                p.rotations["Fan_"+side]=p.rotations["Vault"] @ kit.body_rotation(s*flare*.27,-flare*.54,s*flare)
                tight=10*charge+12*hit if clip in ("Ground_Slam","Attack_Slash") else 0.
                if clip=="Boulder_Toss":
                    tight=21*kit.ease(8,14,t)*kit.ease(32,28,t)-22*hit
                p.rotations["Fingers_"+side]=p.rotations["Hand_"+side] @ kit.body_rotation(0,tight+4*pulse)
            # Keep the prop tucked into the trunk when the hands are empty. Its
            # release is purely visual and never creates a second projectile.
            p.sizes["Stone"]=.0001
            if clip=="Boulder_Toss":
                take=kit.ease(8,13,t)*kit.ease(33,31,t)
                p.sizes["Stone"]=max(.0001,take)
                a,b = [p.head("Hand_"+side) + p.rotations["Hand_"+side] @ Vector((0,-.117,-.266))
                       for side in ("R","L")]
                p.targets["Stone"]=(a+b)*.5 + Vector((0,-.52*kit.ease(29,33,t),0))
                p.rotations["Stone"]=kit.body_rotation(0, -123*kit.ease(10,29,t))


def run(t):
    # The client displays bosses at 116%. Keep a longer loaded stride and a
    # smaller flight phase than the quick two-legged enemies.
    phase=tau*t/26
    swing=cos(phase+.19)
    arc=((0,(-.468,.214,-4)),(1,(-.297,.205,0)),(4,(.216,.205,0)),(6,(.558,.318,16)),
         (9,(.667,.519,39)),(13,(.542,.702,59)),(17,(.083,.645,38)),
         (21,(-.461,.472,9)),(24,(-.582,.317,-12)),(26,(-.468,.214,-4)))
    feet=()
    for side,s in kit.mirror_sides()[::-1]:
        f=(t+(13 if s>0 else 0))%26
        y,z,tilt=kit.sample_targets(arc,f)
        feet+=(s*.397, y+.06, z, s*6,tilt)
    return ((-.073*cos(phase-.6),.021*sin(phase*2),-.105-.055*cos(2*phase-1.4)),
            (1,0,13,-4*swing,0,-9),
            (-1.18,-.51+.496*swing,.856+.112*swing,-5,2+24*swing,-8),
            (1.18,-.51-.496*swing,.856-.112*swing,5,2-24*swing,8),
            (-13,-6,-9,swing*8), feet)


def paired(root, lean, nod, hand, cloak=0):
    """Mirrored hand targets for the two-fist smash, rock heave and spore call."""
    x,y,z,pitch,turn,roll=hand
    return ((0,*root),(0,0,lean,0,0,nod),
            (-x,y,z,turn,pitch,-roll),(x,y,z,-turn,pitch,roll),(cloak,cloak*.7,0,0),FEET)


def animate(P):
    motion=Morel(P,"spartan_warlord",extra=("Vault","Fan_R","Fan_L","Fingers_R","Fingers_L","Stone"))
    motion.breathe(READY,78,.058,9)
    motion.bake("Run",26,run,period=26)
    motion.reaction(READY,.137,16)
    # One shoulder winds back. The opposite palm braces the follow-through.
    load = ((-.106,.042,-.069),(-16,-29,-8,-8,-6,-13),
            (-1.334,-.694,2.283,-12,-85,-16),(.732,-.831,.723,-24,-14,9),(-7,3,6,-7),FEET)
    hit = ((.057,-.294,-.186),(23,32,37,8,7,12),
           (-.016,-2.083,.939,25,-62,17),(1.329,.15,.737,-11,-9,4),(-28,-22,-14,4),FEET)
    follow = ((.129,-.177,-.201),(24,45,29,13,4,6),
              (.492,-1.48,.672,44,-32,3),(1.461,.135,.839,-11,-12,13),(-13,-11,0,7),FEET)
    motion.action("Attack_Slash",[(0,READY),(6,load),(10,hit),(14,follow),(31,READY)])
    # Leave space between the fists and the crown at the top of the wind-up.
    low = paired((-.04,-.218),17,4,(1.432,-.788,.697,-14,4,7),-13)
    high = paired((.044,.028),-12,-18,(1.107,-.56,2.987,-143,9,17),-6)
    drive = paired((-.076,-.069),3,-11,(.861,-1.389,2.562,-109,6,14),-16)
    floor = paired((-.208,-.319),53,19,(.568,-1.854,.629,-4,4,0),-45)
    rise = paired((-.166,-.194),33,13,(.802,-1.397,.723,-8,12,3),-31)
    motion.action("Ground_Slam",[(0,READY),(6,low),(17,high),(22,high),(25,drive),(28,floor),
                                (31,floor),(37,rise),(47,READY)],motion="Attack_Rising",smooth=0)
    take = paired((-.195,-.327),44,18,(.518,-1.408,.658,-4,14,16),-39)
    lift = paired((-.119,-.183),24,2,(.54,-1.582,1.403,-65,26,12),-18)
    carry = paired((.066,.041),-23,-32,(.479,-.816,2.926,-158,12,12),-9)
    cast = paired((-.19,-.155),24,3,(.497,-1.821,1.979,-93,6,8),-23)
    spent = paired((-.141,-.21),32,17,(.841,-1.325,.803,-26,9,3),-23)
    motion.action("Boulder_Toss",[(0,READY),(10,take),(13,take),(19,lift),(25,carry),(28,carry),
                                 (32,cast),(39,spent),(51,READY)],motion="Shield_Bash")
    bow = paired((-.117,-.253),31,22,(.847,-1.076,.908,-17,19,8),-19)
    call = paired((.023,.054),-14,-33,(1.889,-.446,1.892,-67,-36,36),-12)
    echo = paired((-.029,.017),-7,-21,(1.818,-.58,1.508,-49,-24,26),-14)
    motion.action("Roar",[(0,READY),(15,bow),(22,bow),(31,call),(36,echo),(42,call),(56,READY)],motion="War_Cry")
    back = paired((.1,-.128),-14,-19,(1.359,-.191,1.01,-18,11,8),-9)
    kneel = paired((.086,-.408),25,12,(1.18,-.84,.69,-9,8,2),-57)
    down = paired((-.031,-.589),51,38,(1.17,-1.126,.535,-33,11,21),-78)
    motion.action("Death",[(0,READY),(9,back),(23,kneel),(35,down),(49,down)])
