import sys
p=sys.argv[1]+'/crates/openchuck-post/src/convert.rs'; s=open(p).read()
a="""                let metrics = MoveMetrics {
                    length,
                    delta_a,
                    end_radius: radius_of(&to),
                    contact_feed,
                    duration: segment.duration.0,
                };"""
assert s.count(a)==1
s=s.replace(a,a+"""
                eprintln!(
                    "PF {g} {s} x={:.7} y={:.7} z={:.7} a={:.7} xyz_length={:.9} delta_a={:.9} duration={:.9} contact_length={:.9} contact_feed={:.3}",
                    to.x, to.y, to.z, to.a, length, delta_a, segment.duration.0, segment.contact_length.0, contact_feed
                );""")
open(p,'w').write(s)
