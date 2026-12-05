
#### A_pred_and

| nodes | bytes | parse peak MiB | tree retained MiB | compile peak MiB (min–max) | world retained MiB | peak B/node | compile ms | compile result |
|---:|---:|---:|---:|---|---:|---:|---:|---|
| 9,989 | 72,376 | 3.3 | 3.3 | 7.0 (7.0–7.0) | 0.6 | 733 | 10 | ok |
| 24,989 | 177,376 | 8.1 | 8.1 | 17.5 (17.5–17.5) | 1.4 | 735 | 22 | ok |
| 49,989 | 352,376 | 16.2 | 16.2 | 35.2 (35.2–35.2) | 2.9 | 738 | 44 | ok |
| 99,989 | 702,376 | 32.4 | 32.4 | 70.5 (70.5–70.5) | 5.7 | 739 | 77 | ok |
| 199,989 | 1,402,376 | 64.8 | 64.8 | 141.0 (141.0–141.0) | 11.5 | 740 | 152 | ok |
| 399,989 | 2,802,376 | 129.6 | 129.6 | 282.2 (282.2–282.2) | 22.9 | 740 | 298 | ok |
| 697,989 | 4,888,376 | 228.3 | 228.3 | 495.1 (495.1–495.1) | 39.9 | 744 | 510 | ok |

#### B_named_preds

| nodes | bytes | parse peak MiB | tree retained MiB | compile peak MiB (min–max) | world retained MiB | peak B/node | compile ms | compile result |
|---:|---:|---:|---:|---|---:|---:|---:|---|
| 9,979 | 85,682 | 3.3 | 3.3 | 6.7 (6.7–6.7) | 0.7 | 701 | 17 | ok |
| 24,979 | 213,182 | 8.3 | 8.3 | 16.9 (16.9–16.9) | 1.8 | 711 | 37 | ok |
| 49,979 | 425,682 | 16.6 | 16.6 | 34.0 (34.0–34.0) | 3.6 | 714 | 75 | ok |
| 99,979 | 853,140 | 33.2 | 33.2 | 68.3 (68.3–68.3) | 7.2 | 716 | 143 | ok |
| 199,979 | 1,715,640 | 66.4 | 66.4 | 136.8 (136.8–136.8) | 14.5 | 717 | 283 | ok |
| 399,979 | 3,440,640 | 132.9 | 132.9 | 273.8 (273.8–273.8) | 29.0 | 718 | 578 | ok |
| 697,979 | 6,010,890 | 231.9 | 231.9 | 477.9 (477.9–477.9) | 50.6 | 718 | 1026 | ok |

#### D_text_variants

| nodes | bytes | parse peak MiB | tree retained MiB | compile peak MiB (min–max) | world retained MiB | peak B/node | compile ms | compile result |
|---:|---:|---:|---:|---|---:|---:|---:|---|
| 9,990 | 137,654 | 3.2 | 3.2 | 4.6 (4.6–4.6) | 1.2 | 484 | 13 | ok |
| 24,990 | 343,904 | 8.0 | 8.0 | 11.1 (11.1–11.1) | 2.7 | 466 | 30 | ok |
| 49,990 | 687,654 | 16.0 | 16.0 | 22.3 (22.3–22.3) | 5.3 | 467 | 53 | ok |
| 99,990 | 1,375,154 | 32.0 | 32.0 | 44.6 (44.6–44.6) | 10.6 | 467 | 99 | ok |
| 199,990 | 2,750,154 | 63.9 | 63.9 | 89.2 (89.2–89.2) | 21.2 | 467 | 190 | ok |
| 399,990 | 5,500,154 | 127.9 | 127.9 | 178.4 (178.4–178.4) | 42.4 | 468 | 375 | ok |
| 697,990 | 9,597,654 | 224.3 | 224.3 | 318.9 (318.9–318.9) | 78.6 | 479 | 641 | ok |

#### E_adv_ints

| nodes | bytes | parse peak MiB | tree retained MiB | compile peak MiB (min–max) | world retained MiB | peak B/node | compile ms | compile result |
|---:|---:|---:|---:|---|---:|---:|---:|---|
| 9,985 | 23,978 | 0.6 | 0.6 | 0.6 (0.6–0.6) | 0.0 | 60 | 1 | Some(InvalidSchema) |
| 24,985 | 53,978 | 1.1 | 1.1 | 1.1 (1.1–1.1) | 0.0 | 45 | 2 | Some(InvalidSchema) |
| 49,985 | 103,978 | 2.1 | 2.1 | 2.1 (2.1–2.1) | 0.0 | 44 | 3 | Some(InvalidSchema) |
| 99,985 | 203,978 | 4.1 | 4.1 | 4.1 (4.1–4.1) | 0.0 | 43 | 7 | Some(InvalidSchema) |
| 199,985 | 403,978 | 8.1 | 8.1 | 8.1 (8.1–8.1) | 0.0 | 42 | 13 | Some(InvalidSchema) |
| 399,985 | 803,978 | 16.1 | 16.1 | 16.1 (16.1–16.1) | 0.0 | 42 | 21 | Some(InvalidSchema) |
| 697,985 | 1,399,978 | 32.1 | 32.1 | 32.1 (32.1–32.1) | 0.0 | 48 | 38 | Some(InvalidSchema) |

#### F_adv_1key_objs

| nodes | bytes | parse peak MiB | tree retained MiB | compile peak MiB (min–max) | world retained MiB | peak B/node | compile ms | compile result |
|---:|---:|---:|---:|---|---:|---:|---:|---|
| 9,985 | 43,318 | 3.2 | 3.2 | 3.2 (3.2–3.2) | 0.0 | 341 | 4 | Some(InvalidSchema) |
| 24,985 | 103,318 | 8.0 | 8.0 | 8.0 (8.0–8.0) | 0.0 | 337 | 9 | Some(InvalidSchema) |
| 49,985 | 203,318 | 16.1 | 16.1 | 16.1 (16.1–16.1) | 0.0 | 337 | 17 | Some(InvalidSchema) |
| 99,985 | 403,318 | 32.1 | 32.1 | 32.2 (32.2–32.2) | 0.0 | 337 | 30 | Some(InvalidSchema) |
| 199,985 | 803,318 | 64.3 | 64.3 | 64.3 (64.3–64.3) | 0.0 | 337 | 57 | Some(InvalidSchema) |
| 399,985 | 1,603,318 | 128.7 | 128.7 | 128.7 (128.7–128.7) | 0.0 | 337 | 106 | Some(InvalidSchema) |
| 697,985 | 2,795,318 | 226.6 | 226.6 | 226.7 (226.7–226.7) | 0.0 | 341 | 175 | Some(InvalidSchema) |

#### G_adv_wide_obj

| nodes | bytes | parse peak MiB | tree retained MiB | compile peak MiB (min–max) | world retained MiB | peak B/node | compile ms | compile result |
|---:|---:|---:|---:|---|---:|---:|---:|---|
| 9,985 | 100,228 | 1.0 | 1.0 | 1.0 (1.0–1.0) | 0.0 | 109 | 6 | Some(InvalidSchema) |
| 24,985 | 264,898 | 2.5 | 2.5 | 2.6 (2.6–2.6) | 0.0 | 107 | 20 | Some(InvalidSchema) |
| 49,985 | 539,898 | 5.1 | 5.1 | 5.1 (5.1–5.1) | 0.0 | 106 | 38 | Some(InvalidSchema) |
| 99,985 | 1,089,898 | 10.1 | 10.1 | 10.1 (10.1–10.1) | 0.0 | 106 | 72 | Some(InvalidSchema) |
| 199,985 | 2,289,568 | 20.3 | 20.3 | 20.3 (20.3–20.3) | 0.0 | 106 | 136 | Some(InvalidSchema) |
| 399,985 | 4,689,568 | 40.6 | 40.6 | 40.7 (40.7–40.7) | 0.0 | 107 | 278 | Some(InvalidSchema) |
| 697,985 | 8,265,568 | 71.0 | 71.0 | 71.0 (71.0–71.0) | 0.0 | 107 | 496 | Some(InvalidSchema) |

#### H_adv_empty_objs

| nodes | bytes | parse peak MiB | tree retained MiB | compile peak MiB (min–max) | world retained MiB | peak B/node | compile ms | compile result |
|---:|---:|---:|---:|---|---:|---:|---:|---|
| 9,985 | 33,648 | 0.6 | 0.6 | 0.6 (0.6–0.6) | 0.0 | 60 | 1 | Some(InvalidSchema) |
| 24,985 | 78,648 | 1.1 | 1.1 | 1.1 (1.1–1.1) | 0.0 | 45 | 2 | Some(InvalidSchema) |
| 49,985 | 153,648 | 2.1 | 2.1 | 2.1 (2.1–2.1) | 0.0 | 44 | 5 | Some(InvalidSchema) |
| 99,985 | 303,648 | 4.1 | 4.1 | 4.1 (4.1–4.1) | 0.0 | 43 | 8 | Some(InvalidSchema) |
| 199,985 | 603,648 | 8.1 | 8.1 | 8.1 (8.1–8.1) | 0.0 | 42 | 15 | Some(InvalidSchema) |
| 399,985 | 1,203,648 | 16.1 | 16.1 | 16.1 (16.1–16.1) | 0.0 | 42 | 31 | Some(InvalidSchema) |
| 697,985 | 2,097,648 | 32.1 | 32.1 | 32.1 (32.1–32.1) | 0.0 | 48 | 48 | Some(InvalidSchema) |

#### Named and rejected cases

| file | bytes | nodes | mode | result | peak heap MiB | retained MiB | RSS HWM MiB | ms |
|---|---:|---:|---|---|---:|---:|---:|---:|
| r_bytes_over_cap.json | 10,485,761 | n/a | parse | rejected:JSON payload size 10485761 exceeds limit 10485760 | 0.0 | 0.0 | 12.1 | 0 |
| r_bytes_over_cap.json | 10,485,761 | n/a | compile | rejected:Some(InvalidJson):JSON payload size 10485761 exceeds limit 10 | 0.0 | 0.0 | 12.2 | 0 |
| r_depth_over.json | 66 | n/a | parse | ok | 0.0 | 0.0 | 2.1 | 0 |
| r_depth_over.json | 66 | n/a | compile | rejected:Some(InvalidSchema):world root must be a JSON object | 0.0 | 0.0 | 2.2 | 0 |
| r_dup_key_late.json | 4,764,703 | n/a | parse | rejected:duplicate JSON object key "world_id" | 222.9 | 0.0 | 246.8 | 191 |
| r_dup_key_late.json | 4,764,703 | n/a | compile | rejected:Some(InvalidJson):duplicate JSON object key "world_id" | 222.9 | 0.0 | 247.1 | 191 |
| r_syntax_late.json | 4,764,685 | n/a | parse | rejected:JSON syntax error: EOF while parsing an object at line 1 colu | 222.9 | 0.0 | 246.1 | 190 |
| r_syntax_late.json | 4,764,685 | n/a | compile | rejected:Some(InvalidJson):JSON syntax error: EOF while parsing an obj | 222.9 | 0.0 | 247.2 | 192 |
| r_utf8_late.json | 4,764,687 | n/a | parse | rejected:JSON payload is not valid UTF-8 | 0.0 | 0.0 | 6.7 | 0 |
| r_utf8_late.json | 4,764,687 | n/a | compile | rejected:Some(InvalidJson):JSON payload is not valid UTF-8 | 0.0 | 0.0 | 6.7 | 0 |
| w0_locked_door.json | 4,632 | 314 | parse | ok | 0.1 | 0.1 | 2.2 | 0 |
| w0_locked_door.json | 4,632 | 314 | compile | ok | 0.1 | 0.0 | 2.3 | 0 |
| w1_text10mib.json | 10,148,222 | 34574 | parse | ok | 15.7 | 15.7 | 28.7 | 23 |
| w1_text10mib.json | 10,148,222 | 34574 | compile | ok | 43.4 | 11.7 | 51.6 | 251 |
| w1b_text1mib.json | 946,742 | 3704 | parse | ok | 1.5 | 1.5 | 4.7 | 2 |
| w1b_text1mib.json | 946,742 | 3704 | compile | ok | 3.6 | 1.1 | 6.8 | 30 |
| w1q_text10mib_quiet.json | 10,145,798 | 34574 | parse | ok | 15.7 | 15.7 | 28.7 | 23 |
| w1q_text10mib_quiet.json | 10,145,798 | 34574 | compile | ok | 43.4 | 11.7 | 51.4 | 250 |
| w2_nodes_near_cap.json | 4,624,686 | 660319 | parse | ok | 216.8 | 216.8 | 239.1 | 187 |
| w2_nodes_near_cap.json | 4,624,686 | 660319 | compile | ok | 469.5 | 37.8 | 510.3 | 483 |
| w2b_nodes_40k.json | 564,686 | 80319 | parse | ok | 26.4 | 26.4 | 30.7 | 29 |
| w2b_nodes_40k.json | 564,686 | 80319 | compile | ok | 57.1 | 4.6 | 63.8 | 64 |
| w2c_nodes_at_cap.json | 4,890,686 | 698319 | parse | ok | 228.4 | 228.4 | 252.4 | 205 |
| w2c_nodes_at_cap.json | 4,890,686 | 698319 | compile | ok | 495.4 | 40.0 | 539.9 | 503 |
| w2d_nodes_over_cap.json | 4,918,686 | 702319 | parse | rejected:JSON node count exceeds limit 700000 | 228.9 | 0.0 | 253.3 | 201 |
| w2d_nodes_over_cap.json | 4,918,686 | 702319 | compile | rejected:Some(InvalidJson):JSON node count exceeds limit 700000 | 228.9 | 0.0 | 253.1 | 198 |
