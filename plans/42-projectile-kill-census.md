# Projectile `Kill` Remaining-Branch Census

## Scope and method

This census was taken from the preserved 7,630-line `KillCSharp` body at ABI 23 and checked against the
native production allow-list after P23-005. The body contains 345 type-bearing conditions and 390 distinct
explicit numeric type references. Rust currently admits 200 active types. The difference contains 280
explicit references; it is deliberately larger than the final number of unported roots because some numbers
occur only in nested exclusions, ranges, dust/tile tests, or already-covered shared branches.

The implementation queue must therefore use the source branch, not this numeric difference alone, as the
unit of ownership. Each slice below names a contiguous dependency-coherent branch family. Acceptance requires
reviewing every nested condition in that source span, adding restored coverage for every admitted root, and
leaving types outside that reviewed family unsupported.

## Explicit references not in the native allow-list

```text
0 2 3 4 5 9 12 14 15 16 17 20 21 24 27 31 34 36 38 39 40 41 42 44 45 48 51 54
55 69 70 71 76 77 78 79 80 82 83 84 88 89 91 92 93 95 96 99 100 103 104 109 110
114 115 116 117 118 119 120 121 122 123 124 125 126 127 128 132 156 157 158 159 160
161 162 166 167 168 169 170 171 172 173 177 178 179 180 181 183 189 191 194 206 207
225 227 229 239 240 242 245 246 253 257 259 261 263 264 265 267 270 278 279 281 282
283 284 285 286 287 289 302 304 306 308 309 312 321 323 330 337 355 357 359 370 371
377 378 379 385 389 399 405 408 410 411 412 413 414 415 416 417 418 424 426 435 436
440 441 442 443 444 448 449 452 453 454 459 462 467 468 469 471 472 474 475 477 479
483 484 485 495 497 501 503 505 506 510 514 520 521 522 523 532 566 567 568 576 577
583 584 597 599 606 621 629 638 639 640 655 660 669 682 684 709 711 712 719 723 724
725 726 727 728 729 731 732 761 762 763 772 836 837 868 869 876 907 909 928 931 932
936 955 967 968 969 981 985 996 1005 1006 1013 1014 1021 1023 1024 1026 1037 1039
1047 1048 1049 1053 1055 1057 1078 1080 1091 1092 1097 1110 1111 1115 1117 1120
1122 1124 1133 1134
```

## Ordered implementation bands

| Band | Preserved source span | Branch family | Main dependency class |
|---|---:|---|---|
| K01 | 78447-79386 | pre-common special deaths | player/channel state, child cleanup, sound, particles, networking |
| K02 | 79387-80803 | explosion tail and adjacent effects | Damage, dust/gore, world items, NPC/projectile spawn |
| K03 | 80804-81704 | world/entity effect roots | NPC/item/projectile spawn, buffs, mounts, networking |
| K04 | 81705-82851 | compact post-explosion presentation | trail/dust recipes, tile scans, lighting and sounds |
| K05 | 82852-83251 | legacy visual and child-spawn chain | dust/gore, child projectile spawn, owner gates |
| K06 | 83252-84027 | non-pet dispatch, first segment | world mutation, random draws, item/NPC/projectile spawn |
| K07 | 84028-84630 | non-pet dispatch, second segment | pet/projectile cleanup, buffs, tile checks, networking |
| K08 | 84631-85250 | elemental and weapon deaths | dense dust/gore recipes and owner-gated children |
| K09 | 85251-86000 | large legacy effect chain | shared visual recipes, RNG, lighting, sounds |
| K10 | 86001-86076 | final owner-gated tails | child projectiles and special world effects |

The detailed numbered rows in plan 41 split these bands further so no implementation task is allowed to turn
into an unbounded “finish Kill” job. Dynamic `ProjectileID.Sets` gates, `Main.projPet[type]`, range branches,
and type checks on dust, tiles, NPCs, or other projectiles are explicitly reviewed within their containing
row and are not counted as independently accepted projectile roots.

## Completion rule

ABI 23 is not complete when every number above appears in Rust. It is complete only when every substantive
branch in `KillCSharp` is either native-owned or proven to be a thin managed service, the unsupported counter
is zero across the exhaustive generated corpus, the command/RNG tapes match, and the final visible and
600-tick checkpoints pass.
