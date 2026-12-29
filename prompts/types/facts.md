# Facts: size, length, safe areas, reading, flashes

Read on 2026-12-30. Platforms change these pages: open the link before a paid or a store delivery. "Not confirmed" means that the page itself did not open for us.

## Where it plays

| Place | Shape and size | Length | Sound and safe area |
|---|---|---|---|
| Instagram Reels ad ([Meta](https://www.facebook.com/business/ads-guide/update/video/instagram-reels)) | 9:16, 1440x2560 | up to 15 min | keep text out of the top 14%, the bottom 35% and 6% at each side |
| Instagram Stories ad (not confirmed) | 9:16 | | top 14%, bottom 20% |
| TikTok ad ([TikTok specs](https://ads.tiktok.com/help/article/video-ads-specifications?lang=en)) | 9:16, 16:9 or 1:1 | up to 10 min; message in 3 s, hook in 6 s ([TikTok](https://ads.tiktok.com/help/article/creative-best-practices)) | made for sound on; the safe area is a file you download, and it changes with the caption |
| YouTube ad ([Google Ads](https://support.google.com/google-ads/answer/2375464)) | 16:9 or 9:16 | bumper 5 to 6 s; skip button after 5 s | |
| YouTube end screen ([YouTube](https://support.google.com/youtube/answer/6388789)) | up to 4 parts on 16:9 | the last 5 to 20 s; the video is 25 s or more | keep that time calm |
| YouTube Shorts ([help](https://support.google.com/youtube/answer/10343433), not confirmed) | 9:16 | up to 3 min | |
| LinkedIn ad ([LinkedIn](https://www.linkedin.com/help/lms/answer/a424737)) | 4:5 advised (up to 1080x1350); also 16:9, 1:1, 9:16 | 3 s to 30 min; 15 to 30 s advised | under 30 fps as written; a film under 30 s loops until 30 s |
| Apple app preview ([Apple](https://developer.apple.com/help/app-store-connect/reference/app-information/app-preview-specifications)) | 886x1920 for current iPhones | 15 to 30 s | 30 fps at most; starts muted; only the app itself |
| Google Play ([Google Play](https://support.google.com/googleplay/android-developer/answer/9866151?hl=en)) | a YouTube link | the first 30 s can start by themselves | starts muted; real app within 10 s |
| Product Hunt gallery ([help](https://help.producthunt.com/en/articles/17834537-4-build-your-product-page)) | pictures 1270x760 | | |
| GitHub README ([docs](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/attaching-files)) | GIF up to 10 MB; video up to 10 MB, 100 MB on a paid plan | | MP4, MOV or WebM |
| Email GIF (common advice, no standard) | under 1 MB | | some mail apps show only the first frame |
| Television, 16:9 ([EBU R 95](https://knowledgehub.ebu.ch/publications/r095)) | 1920x1080 | | action 3.5% and text 5% from each edge: 96 px at the sides, 54 px at the top and bottom |
| Public screen (varies) | 1920x1080 or 1080x1920 | 8 to 15 s, set by the owner | no sound |

vawe finals are 60 fps, and `bin/vawe ship` has no flag for another rate yet. Convert the file before you send it to Apple or LinkedIn.

## Reading

- The vawe rule wins in a film: 4 words or more need 0.6 s for each word after the line stops; a shorter line needs 1.2 s or more (`taste/rules/readable-hold.md`).
- Captions follow Netflix: at least 0.83 s, at most 7 s for each one ([Netflix](https://partnerhelp.netflixstudios.com/hc/en-us/articles/215758617)).
- A calm voice reads about 130 to 150 words a minute: 30 s is about 70 words ([Boords](https://boords.com/video-script-template/explainer)).
- Contrast: 4.5:1 for text, 3:1 for large text ([WCAG](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)). Measure it on the worst frame behind the text.

## Sound off

Apple and Google Play start videos muted. TikTok expects sound. So the place decides: check the table, then make the film work without sound when the place is muted. The well-known "85% watch with no sound" comes from a few publishers in 2016 ([Digiday](https://digiday.com/media/silent-world-facebook-video/)), not from a study.

## Flashes

- At most 3 flashes in any one second over a large part of the frame ([WCAG](https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html)). Red counts as worse.
- A loop must pass while it loops.
- Fine moving stripes can trouble the same people. Slow them down or make them larger.

## Numbers that move

- Moving from one chart to the next helps people follow the change when each frame between is a true chart and the steps come one at a time ([Heer and Robertson](https://idl.uw.edu/papers/animated-transitions)).
- People like animated trends and follow them fast in a talk, but they make more mistakes than with still small charts ([Robertson and others](https://faculty.cc.gatech.edu/~stasko/papers/infovis08-anim.pdf)). Show the race, then hold a still.
- Animation does not teach better by itself; it is often too fast or too full to follow ([Tversky and others](https://hci.stanford.edu/courses/cs448b/papers/Tversky_AnimationFacilitate_IJHCS02.pdf)).

## Interface timing

A control changes in 0.1 to 0.5 s, and it leaves faster than it arrives ([NN/g](https://nngroup.com/articles/animation-duration)). A film can be slower, since the viewer watches and does not wait.
