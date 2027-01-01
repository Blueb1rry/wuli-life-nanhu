// Packed look controls: cloud cover [0..1], then rain [1..2],
// indoor shelter and a short reflected pulse at the muzzle.
uniform vec3 WeaponLight;

// Only the four marked weapons use this branch. The texture atlas,
// ordinary unpainted geometry and the thermal palette stay independent.
vec3 weaponFinish(vec3 base, vec3 n, vec3 v, vec3 l, vec2 uv) {
    float finish = floor(-uv.x + 0.5);
    bool glass = finish > 7.5;
    bool wood = finish == 7.0;
    bool metal = finish == 4.0 || finish == 5.0;
    bool edge = finish == 5.0;
    float matte = finish == 6.0 ? 1.0 : 0.0;
    float hall = WeaponLight.y;
    float rain = max(0.,WeaponLight.x-1.)*(1.-hall);
    float cloud = max(hall,min(1.,WeaponLight.x));
    float ndv = clamp(dot(n,v),0.,1.);
    float fresnel = (1.-ndv)*(1.-ndv);
    vec3 r = reflect(-v,n);
    float up = n.y*.5+.5;
    float sun = max(0.,dot(n,l));
    float warm = smoothstep(.68,1.62,abs(LightDir.x))*(1.-cloud);
    vec3 key = mix(vec3(1.0,.975,.945), vec3(1.1,.82,.57), warm);
    vec3 dome = mix(vec3(.59,.77,1.),vec3(.81,.88,.96),cloud);
    dome = mix(dome,vec3(.92,.82,.71),hall);
    vec3 fill = mix(vec3(.45,.375,.32),dome,up);
    float horizon = smoothstep(-.22,.21,r.y);
    vec3 env = mix(vec3(.39,.30,.22),dome,horizon);

    // Object-space fibres stay on the handguard when the rifle swings.
    if (wood) {
        float y = (uv.x+7.) * 153.;
        float z = uv.y * 17.;
        float grain = y + .52*sin(z*.68+y*.36)+.18*sin(z+y*.8);
        float rings = .65*sin(grain*2.1)+.35*sin(grain*5.6+.7*sin(z*.74));
        base *= vec3(1.04,.95,.82) + vec3(.14,.18,.16)*rings;
    }

    // Broad, view-dependent sky and a thinner reflected horizon on
    // machined surfaces. A roof softens the key and warms the fill.
    float rough = metal ? (edge ? .18 : .32) : (wood ? .5 : .63+.25*matte);
    rough = max(.1, rough-.13*rain);
    float strip = dot(r,vec3(.37,.87,-.32));
    float band = 1.-smoothstep(.015,.035+.51*rough,abs(strip-.27));
    float panel = 1.-smoothstep(.025,.12+.29*rough,abs(r.y+.19*r.x-.53));
    band += .6*panel*mix(1.,.42,cloud);
    float sheen = (metal ? .135 : .044)*(1.-.55*matte);
    float nh = max(dot(n,normalize(l+v)),0.);
    float spec = pow(nh, mix(112.,8.,rough))*(.2+.8*sun);
    vec3 result = base*(fill*.81+vec3(.21)+key*(sun*(.55-.35*cloud)+.07*cloud));
    result += vec3(.016,.019,.022)*(.48+up);
    result += env*sheen*(.15+.83*fresnel+.4*horizon+.9*band)*(1.0+.37*rain);
    result += key*spec*(.62-.45*cloud)*(1.-rough)*(edge ? .98 : .59);
    if (glass) {
        vec2 q = vec2((uv.x+8.)/.32,uv.y);
        float radius = length(q);
        vec3 ray = normalize(r + vec3(q.x*.14,q.y*.28,0.));
        float arc = 1.-smoothstep(.02,.18,abs(dot(ray,vec3(.33,.91,-.25))-.31));
        vec3 film = mix(vec3(.15,.53,.61),vec3(.44,.27,.65),smoothstep(.45,.97,radius));
        result = base*.89+env*film*(.15+.35*arc+.55*fresnel);
        result += vec3(.47,.78,.89)*.27*smoothstep(.63,.81,radius)*arc;
    }
    return result + vec3(1.,.49,.14) * (.018+.105*up) * WeaponLight.z;
}
