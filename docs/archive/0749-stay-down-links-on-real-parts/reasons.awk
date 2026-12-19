# Numbers the declines of stay_down_link_measured and, at the stock decline
# of the amended check, prints the excess when asked.
BEGIN { n = 0 }
/^fn stay_down_link_measured\($/ { inside = 1 }
inside && /^}$/ { inside = 0 }
inside && /return Ok\(StayDown::Declined\);/ {
    if (n == 6 && fine) {
        print "        if earlier && crate::link_stats::detail() {"
        print "            let worst = (0..=steps * SUB)"
        print "                .map(|j| top_at(j as f64 / SUB as f64, 0.0, Some((true, fine_spread))))"
        print "                .fold(f64::NEG_INFINITY, f64::max);"
        print "            eprintln!(\"excess\\t{:.4}\", worst - ends);"
        print "        }"
    }
    sub(/return Ok\(StayDown::Declined\);/, "{ crate::link_stats::declined(" (n + 0) "); return Ok(StayDown::Declined); }")
    n++
}
/let fine_spread = / { fine = 1 }
{ sub(/failed_links < STAY_DOWN_PATIENCE/, "failed_links < crate::link_stats::patience(STAY_DOWN_PATIENCE)"); print }
