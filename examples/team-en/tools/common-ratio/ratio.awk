BEGIN {
    if (count !~ /^[0-9]+$/ || total !~ /^[0-9]+$/ || total + 0 == 0) exit 1
    printf "%s/%s (%.1f%%)\n", count, total, 100 * count / total
}
