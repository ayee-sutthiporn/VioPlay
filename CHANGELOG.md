# VioPlay

แต่ละหัวข้อคือข้อความที่ผู้ใช้เห็นตอนแอปแจ้งว่ามีรุ่นใหม่ เขียนหัวข้อของรุ่นนั้นก่อนรัน `scripts\release.ps1` โดยแยก `### th` `### en` `### zh` แอปจะแสดงภาษาที่ผู้ใช้เลือก

## 0.13.0
### th
- ปรับแต่งเสียงได้ทั้งหนังและเพลง: มีเสียงสำเร็จรูป 11 แบบ หรือปรับเอง 10 ย่านแล้วตั้งชื่อบันทึกไว้
- เปิดจากปุ่มข้างปุ่มระดับเสียงในหน้าเพลง หรือคลิกขวาที่หนังแล้วเลือก “ปรับแต่งเสียง”
- แก้โหมดเสียงที่ทำให้เสียงเบาลง ตอนนี้จะดังกว่าเดิมชัดเจน ถ้าเคยเร่งเสียงชดเชยไว้ให้ลดลงก่อน
- แก้การกดสุ่มหรือเล่นซ้ำในหน้าเพลงที่ไปเปลี่ยนค่าที่ตั้งไว้ของหน้าหนัง

### en
- Sound settings for films and music: eleven ready-made sounds, or set ten bands yourself and save them under a name
- Open them with the button next to the volume on the music page, or right-click a film and choose “Sound”
- Sound modes no longer make everything quieter. They are now noticeably louder, so turn the volume down first if you had raised it to make up
- Shuffle and repeat on the music page no longer change what was chosen for films

### zh
- 影片和音乐均可调节音效：内置 11 种音效，也可自行调整 10 个频段并命名保存
- 在音乐页面点击音量旁的按钮，或在影片上右键选择“音效调节”
- 修复了音效模式让声音变小的问题。现在明显更响，如果之前调高过音量请先调低
- 修复了在音乐页面切换随机或循环播放会改动影片设置的问题

## 0.12.0
### th
- หน้าเพลงมีแบบแนวนอน: เพลงอยู่ข้างหนึ่ง รายการเพลงอยู่อีกข้าง สลับกับแนวตั้งได้จากปุ่มมุมขวาบน
- ลากรายการเพลงไปชิดซ้ายหรือขวาเพื่อเปลี่ยนเป็นแนวนอน ลากออกเพื่อแยกเป็นหน้าต่าง หรือลากไปไว้ใต้ตัวเล่นเพื่อกลับเป็นแนวตั้ง
- โปรแกรมจำแบบที่ใช้ล่าสุด และจำขนาดหน้าต่างของแต่ละแบบ

### en
- A wide layout for music: the song on one side and the list on the other, switched with the button at the top right
- Drag the song list to the left or right side for the wide layout, out to float it, or under the player to go back to tall
- The layout you used last is remembered, and each keeps its own window size

### zh
- 音乐窗口新增横向布局：歌曲在一侧，列表在另一侧，用右上角按钮切换
- 将歌曲列表拖到左侧或右侧即切换为横向，拖出则成为独立窗口，拖到播放器下方则恢复纵向
- 记住上次使用的布局，两种布局各自记住窗口大小

## 0.11.0
### th
- หนังกับเพลงอยู่คนละหน้าต่าง เปิดเพลงระหว่างดูหนังได้ เล่นพร้อมกันได้ ระดับเสียงแยกกัน ปิดบานไหนอีกบานยังอยู่
- ปุ่มย่อของหน้าต่างเพลงย่อเป็นมินิเพลเยอร์ และปักหมุดให้อยู่บนหน้าต่างอื่นได้
- รายการเพลงแสดงปกและคลื่นเพลงของแต่ละเพลง
- เพลย์ลิสต์เรียงตามชื่อ ลากสลับลำดับได้ หรือคลิกขวาเรียงตามชื่อใหม่
- ปุ่มเปิดไฟล์และตั้งค่าย้ายไปอยู่ใต้รายการเพลง ปุ่มระดับเสียงอยู่มุมซ้ายบน
- หน้าต่างเพลงไม่ขยายเต็มจอแล้ว และคลื่นเพลงของเพลงที่บันทึกมาดังไม่เป็นแท่งเท่ากันหมด

### en
- Films and music now have windows of their own: play a song while a film runs, each with its own volume, and closing one leaves the other
- Minimising the music window turns it into the mini player, which can be pinned above other windows
- The song list shows each song's cover and waveform
- Playlists are in name order; drag songs to reorder them, or right-click to sort by name again
- The open and settings buttons moved under the song list, and the volume button to the top left
- The music window no longer maximises, and loud recordings no longer draw a flat waveform

### zh
- 影片和音乐现在各有独立窗口：看片时也能播放歌曲，两者同时播放、音量分开，关闭其中一个不影响另一个
- 最小化音乐窗口会变成迷你播放器，可固定在其他窗口之上
- 歌曲列表显示每首歌的封面和波形
- 播放列表按名称排序；可拖动调整顺序，或右键重新按名称排序
- 打开文件和设置按钮移到歌曲列表下方，音量按钮移到左上角
- 音乐窗口不再最大化；音量很大的录音波形不再是一条平线

## 0.10.0
### th
- หน้าเพลงดีไซน์ใหม่ สีเปลี่ยนตามปกของแต่ละเพลง ปกใหญ่ และรายการเพลงแสดงชื่อศิลปิน
- เพลย์ลิสต์: สร้างและตั้งชื่อเองได้ เพิ่มเพลงจากคลิกขวา ปุ่มเพิ่มเพลง หรือลากไฟล์มาวาง
- มินิเพลเยอร์ลอยอยู่บนหน้าต่างอื่น เลือกได้ระหว่างแถบเล็กกับลูกแก้วกลม
- ปุ่ม “เพลง” บนหน้าหลัก เล่นต่อจากเพลงหรือเพลย์ลิสต์ล่าสุด
- คลิกที่คลื่นเพลงไม่เปลี่ยนแบบแล้ว เลือกแบบและสีจากคลิกขวา

### en
- A new music page in the colours of each song's cover, with a large cover and the artist in the song list
- Playlists you make and name, filled from the right-click menu, the add button or by dropping files
- A mini player that floats over other windows, as a small bar or a round bubble
- A Music button on the main page that goes on with the last song or playlist
- Clicking the waves no longer changes their style; right-click to choose style and colour

### zh
- 全新音乐界面：颜色随每首歌的封面变化，封面更大，歌曲列表显示歌手
- 播放列表：可自行创建和命名，通过右键菜单、添加按钮或拖放文件添加歌曲
- 悬浮在其他窗口之上的迷你播放器，可选小条或圆形悬浮球
- 主页新增“音乐”按钮，继续播放上次的歌曲或播放列表
- 点击波形不再切换样式，右键选择样式和颜色

## 0.9.0
### th
- เครื่องเล่นเพลง: เปิดไฟล์เสียง (mp3, flac, m4a, aac, wav, ogg, opus, wma) แล้วได้หน้าต่างแนวตั้ง มีปก คลื่นตามจังหวะเพลง 5 แบบ 6 สี และรายการเพลงในโฟลเดอร์ สุ่มและเล่นซ้ำได้ ลากรายการเพลงแยกเป็นหน้าต่างติดข้างได้ และเลือกให้ VioPlay เปิดไฟล์เพลงได้ในตั้งค่า
- เมนูบนหน้าหลักเหลือเท่าที่ใช้ ปุ่มแก้ไฟล์หมวดย้ายไปที่ตั้งค่า › ทั่วไป
- เมนู “ตั้งชื่อใหม่ทั้งหมด”
- ตั้งชื่อแบบ ชื่อไทย (ชื่อต้นฉบับ) (ปี) จาก TMDB และเลือกให้ Claude ค้นเว็บหาชื่อไทยได้
- ให้ AI ตั้งชื่อแล้วได้ชื่อเดิม จะมีข้อความบอก
- แถบเลื่อนแบบใหม่ บางและเข้ากับแอป
- เรียงอันดับตามคะแนน TMDB ได้ พร้อมเลขอันดับบนการ์ด
- เมนูข้างแยกสีหมวดใหญ่และหัวข้อย่อย อ่านง่ายขึ้น

### en
- A music player: songs (mp3, flac, m4a, aac, wav, ogg, opus, wma) open in a tall window with the cover, five styles of moving waves in six colours and the songs of the folder, with shuffle and repeat; the song list can be dragged out into a window of its own that snaps to the player. The settings can have VioPlay open music files
- A shorter menu on the main page; the category file is now under Settings › General
- Rename all cards at once
- Name cards from TMDB, and optionally let Claude search the web for a Thai title
- A message when the AI gives a card the name it already has
- Slimmer scrollbars that match the app
- Sort by TMDB score, with each place shown on its card
- The side menu colours its categories and the choices under them, so the levels read apart

### zh
- 音乐播放器：打开音频文件（mp3、flac、m4a、aac、wav、ogg、opus、wma）时显示竖版窗口，包含封面、五种随音乐跳动的波形（六种颜色）和文件夹内的歌曲，支持随机和循环播放；歌曲列表可拖出为独立窗口并吸附在播放器旁；可在设置中让 VioPlay 打开音乐文件
- 主页菜单更精简，分类文件移至“设置 › 常规”
- 可一次为所有卡片重新命名
- 可用 TMDB 的名称为卡片命名，也可让 Claude 上网查找泰语片名
- AI 给出的名称与原来相同时会显示提示
- 更纤细、与界面一致的滚动条
- 可按 TMDB 评分排序，卡片上显示名次
- 侧边菜单用颜色区分大类和子项，层级更清晰

## 0.8.0
### th
- เมนูด้านข้าง (กด ☰ เปิดปิด) แยกเป็น หนัง ซีรีส์ การ์ตูน และอื่น ๆ แล้วกรองตามแนว ประเทศ ชุดภาค และคีย์เวิร์ดซ้อนกันได้
- ค้นหาชื่อเรื่องได้ (Ctrl + F)

### en
- A side menu (☰) with Movies, Series, Cartoons and Others, narrowed by genre, country, collection and keyword together
- Search titles (Ctrl + F)

### zh
- 侧边菜单（☰）分为电影、剧集、动画和其他，可同时按类型、地区、系列和关键词筛选
- 搜索片名（Ctrl + F）

## 0.7.0
### th
- เมื่อเปิด TMDB หน้าแรกจัดหมวดตามแนวของ TMDB และกรองย่อยได้ตามแนวรอง ประเทศ/อนิเมะ ชุดภาค และคีย์เวิร์ด
- หาข้อมูลหนังเจอมากขึ้น: ถ้าค้นด้วยชื่อเต็มไม่เจอ จะลองชื่อที่สั้นลง

### en
- With TMDB on, the main page is sorted by TMDB genre, narrowed by second genre, anime or country, collection and keyword
- More films are found on TMDB: a long title that finds nothing is tried again shorter

### zh
- 开启 TMDB 后，首页按 TMDB 类型分类，可再按其他类型、地区或动画、系列和关键词筛选
- 更容易匹配到影片信息：长片名搜不到时会用更短的名称再试

## 0.6.0
### th
- หน้ารายละเอียดหนัง: โปสเตอร์ เรื่องย่อ นักแสดง ผู้กำกับ ความยาว และแนว (เมื่อเปิด TMDB)
- คลิกการ์ดเพื่อดูรายละเอียด หรือกดปุ่มเล่นบนการ์ดเพื่อเล่นทันที

### en
- A page for each film: poster, summary, cast, director, length and genres (with TMDB on)
- Click a card for its page, or the play button on the card to play at once

### zh
- 影片详情页：海报、简介、演员、导演、时长和类型（需开启 TMDB）
- 点击卡片查看详情，或点卡片上的播放按钮直接播放

## 0.5.1
### th
- เมื่อเปิด TMDB หน้ารายการแสดงโปสเตอร์หนังแนวตั้ง
- จัดหมวดหมู่ตามแนวหนังจาก TMDB ได้จากเมนู "จัดการหมวด"

### en
- With TMDB on, the library shows film posters
- The Categories menu can sort films by their TMDB genre

### zh
- 开启 TMDB 后，影片列表显示海报
- 可在“分类管理”中按 TMDB 类型自动分类

## 0.5.0
### th
- เลือกโฟลเดอร์หนังได้หลายโฟลเดอร์จากหลายไดรฟ์
- คลิกขวาเอาหนังออกจากรายการ หรือลบไฟล์ลงถังรีไซเคิล
- แสดงโปสเตอร์ ปี คะแนน และเรื่องย่อจาก TMDB (ปิดไว้ เปิดได้ในตั้งค่า)
- แก้จอเขียวหรือจอดำเมื่อเปลี่ยนโหมดภาพ
- เมนูคลิกขวาแสดงปุ่มลัด และเพิ่ม PageUp / PageDown เปลี่ยนตอน
- หน้าหลักเอาโลโก้ที่ซ้ำกับ Title bar ออก
- แก้แถบชื่อเรื่องตอนเต็มจอบังแผงปรับภาพและรายการเล่น

### en
- Film folders can be several, on several drives
- Right-click to remove a film from the list, or move its files to the Recycle Bin
- Posters, year, score and summary from TMDB (off until you turn it on in Settings)
- Fixed a green or black picture after changing the picture mode
- The right-click menu shows the keys; PageUp / PageDown change episode
- Removed the second logo on the library page
- In full screen the name bar no longer covers the picture panel and playlist

### zh
- 可添加多个影片文件夹，分布在多个硬盘上
- 右键可将影片从列表移除，或将文件移到回收站
- 显示来自 TMDB 的海报、年份、评分和简介（默认关闭，可在设置中开启）
- 修复切换画面模式后出现绿屏或黑屏
- 右键菜单显示快捷键；新增 PageUp / PageDown 切换剧集
- 去掉首页与标题栏重复的图标
- 全屏时片名栏不再遮挡画面面板和播放列表

## 0.4.0
### th
- Title bar ใหม่ของ VioPlay เอง แสดงชื่อเรื่อง ตอนเต็มจอชื่อเรื่องอยู่ด้านบน
- ตอนถัดไปเล่นต่อทันทีเมื่อจบตอน
- กด Enter เพื่อเต็มจอ
- กดโลโก้เพื่อกลับหน้าแรก
- หน้าตั้งค่าแยกหมวด ทั่วไป วิดีโอ เสียง ซับ AI ปุ่มลัด เกี่ยวกับ
- ปุ่มลัดเพิ่ม: Ctrl + , และ Ctrl + 1 ถึง 7 เปิดตั้งค่า, V อัตราส่วนภาพ, [ ] ความเร็ว, P ภาพและเสียง, L รายการเล่น

### en
- VioPlay has its own title bar, with the name of the film; in full screen the name is at the top
- The next episode starts as soon as one ends
- Enter switches full screen
- The logo takes you back to the first page
- Settings are split into General, Video, Audio, Subtitles, AI, Shortcuts and About
- New keys: Ctrl + , and Ctrl + 1 to 7 for settings, V aspect ratio, [ ] speed, P picture and sound, L playlist

### zh
- VioPlay 使用自己的标题栏并显示片名；全屏时片名显示在顶部
- 一集播完立即播放下一集
- 按 Enter 切换全屏
- 点击图标返回首页
- 设置分为常规、视频、音频、字幕、AI、快捷键和关于
- 新增快捷键：Ctrl + , 与 Ctrl + 1 至 7 打开设置，V 画面比例，[ ] 速度，P 画面与声音，L 播放列表

## 0.3.0
### th
- เปลี่ยนภาษาได้: ไทย อังกฤษ จีน (ตั้งค่า › เล่นวิดีโอ)
- ตัวติดตั้งรองรับสามภาษา

### en
- The app now speaks Thai, English and Chinese (Settings › Playback)
- The installer comes in the three languages too

### zh
- 支持泰语、英语和中文（设置 › 播放）
- 安装程序同样支持三种语言

## 0.2.0
- อัปเดตแอปได้จากในแอป พร้อมบอกว่ารุ่นใหม่เปลี่ยนอะไร
- ดูเลขเวอร์ชันได้ที่ ตั้งค่า › เกี่ยวกับ
- ทำซับไทยด้วย AI จากซับเดิมหรือจากเสียงพูด
- ห้องลับเก็บไฟล์ไว้ในโฟลเดอร์ซ่อน และซ่อนชื่อโฟลเดอร์
- ไอคอนไฟล์วิดีโอแยกสีตามนามสกุล
- ปิดโปรแกรมได้ทันที ไม่ต้องรอ
