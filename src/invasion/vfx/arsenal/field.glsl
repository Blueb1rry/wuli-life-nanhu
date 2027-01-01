// Upper half is albedo with baked occlusion. Lower half carries tangent
// normal XY and the response derived from the author's metal/roughness
// or specular/gloss map. No extra texture unit on WebGL 1.
vec3 fieldLight(vec3 base, vec2 uv, vec3 n, vec3 v, vec3 l, vec4 tangent) {
    vec3 data = texture2D(Texture, uv + vec2(0., .5)).rgb;
    vec2 slope = (data.xy * 2. - 1.) * .86;
    vec3 axis = tangent.xyz * 2. - 1.;
    vec3 t = axis - n * dot(n, axis);
    t *= inversesqrt(max(.0001, dot(t,t)));
    vec3 b = cross(n,t) * (2. * step(.5,tangent.w) - 1.);
    n = normalize(n * sqrt(max(.03, 1. - dot(slope,slope))) + slope.x*t + slope.y*b);
    float sun = max(0., dot(n,l));
    float sky = .5 + .5 * n.y;
    float hall = WeaponLight.y;
    float cloud = max(hall,min(1.,WeaponLight.x));
    float wet = max(0.,WeaponLight.x-1.)*(1.-hall);
    float coat = clamp(data.z + .19*wet, .04, .97);
    float rim = pow(1. - clamp(dot(n,v),0.,1.), 3.);
    vec3 r = reflect(-v,n);
    vec3 env = mix(vec3(.36,.29,.23),vec3(.72,.84,1.),smoothstep(-.16,.52,r.y));
    env = mix(env, vec3(.58,.55,.5), hall*.66);
    float panel = smoothstep(.73,.98,dot(r,normalize(vec3(-.55,.84,.33))));
    float edge = 1. - smoothstep(.02,.17,abs(r.y-.31));
    vec3 key = mix(vec3(1.,.94,.83),vec3(.95,.98,1.),cloud);
    vec3 ambient = mix(vec3(.49,.45,.42),vec3(.78,.85,.94),sky);
    float glint = pow(max(dot(n, normalize(l+v)),0.),mix(12.,135.,coat));
    vec3 bounce = env*(.017 + .072*coat + rim*(.082+.12*coat)
        + (.055*edge+.15*panel)*coat);
    base += vec3(.042,.045,.05) * (1. - smoothstep(.055,.32,length(base)));
    return base*(ambient+key*sun*(.64-.34*cloud)) + bounce
        + key*glint*(.039+.37*coat)*(.96-.62*cloud)*sun
        + vec3(1.,.57,.20)*WeaponLight.z*(.04+.22*max(-n.z,0.));
}
