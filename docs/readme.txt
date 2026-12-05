Chalarmo!
by ALS-softwhere

Welcome to chalarmo!
Headings will be stated by a number (#) sign. A subheading will have two of them (##).

#Table of contents
1. chalarmo, what is it?
2. installing and running
3. overview and how to use
3.1. the main window
3.2. the alarm creation window
3.3. starting, stopping, pausing, editing, and deleting an alarm
3.4. when an alarm goes off
3.5. the system tray
4. settings
5. updates
6. accessibility
7. credits

#chalarmo, what is it?
Chalarmo is a small, fast app that was made to quickly create and manage alarms on your computer. It was also a coding experiment of mine, as well.

#installing and running
Chalarmo doesn't need installing. Download the zip from the releases page, extract it anywhere you like, and run chalarmo.exe.
Keep chalarmo.exe together with the libs folder that sits next to it; that's where chalarmo keeps the libraries it needs to make sound and to talk. Your alarms are saved in an "alarms" folder, and your settings in settings.cfg, both created right next to the program. That means chalarmo is portable: move the whole folder wherever you like and your alarms come with it.

#overview and how to use
Luckily, this program is very self-explanatory. This readme isn't even needed, but it's nice to have.
The following subheadings walk you through it.

##the main window
When you open chalarmo you get a list of your alarms. Each row shows its name, its time, how it repeats, and its current state: running, paused, stopped, or, if you snoozed it, how long is left until it rings again. If the list is empty, you just haven't made any alarms yet.

##the alarm creation window
Press Control + N, or open the File menu and choose New Alarm, to open the creation window. From top to bottom:
- Name: optional. Leave it blank and chalarmo will name it for you.
- Hour, Minute, and Second: these start at the current time, but you can set them to anything. Yes, chalarmo does seconds!
- AM or PM.
- Alarm sound: pick one of the two sounds that come with chalarmo, or any of your Windows system sounds. Each one plays as you move onto it, so you can hear it before you choose. There is also a button to pick a sound file of your own.
- Daily, or tick the specific days of the week you want. If you don't tick anything, the alarm goes off once.
- Finally, press Create Alarm. Chalarmo plays a short sound and tells you the alarm was created.

##starting, stopping, pausing, editing, and deleting an alarm
Select an alarm in the list and press the applications key (the menu key on your keyboard), or right click it, for a menu:
- Start: arm the alarm so it will go off.
- Pause: switch it off for now; Start turns it back on.
- Stop: switch it off.
- Edit: open the creation window again, already filled in with this alarm's settings, so you can change it.
- Delete: remove the alarm for good.

##when an alarm goes off
The chalarmo window jumps to the front, even if it was tucked away, and the sound plays over and over until you choose one of:
- Snooze: go quiet for five minutes, then ring again. The list counts the time down for you.
- Stop: go quiet. A repeating alarm will still ring at its next time; a one-time alarm is finished.
- Pause: go quiet and switch the alarm off until you Start it again.

##the system tray
Closing the window, with the X or with Alt + F4, does not quit chalarmo; it hides it down by the clock, in the system tray, so your alarms keep working. Rest the mouse on the tray icon and it tells you how many alarms are running. Double click the icon to bring the window back. To really quit, right click the tray icon and choose Quit. If alarms are still running when you quit, chalarmo asks whether to stop them all or pause them all. Paused alarms come back on their own the next time you open chalarmo; and if their time went by while chalarmo was closed, it offers to restart them.

#settings
Open the File menu and choose Settings:
- Minimize to tray when closing: on by default. Turn it off if you would rather the X and Alt + F4 actually quit chalarmo.
- Check for updates at startup.

#updates
When it starts, chalarmo quietly checks whether a newer version is out. If there is one, a window shows your version, the newest version, and what changed, with a button to download it. You can turn this off in settings.

#accessibility
Chalarmo was built to be used with a screen reader. Every control is labelled, and chalarmo speaks to you through whatever you have running, whether that is a screen reader or Windows' own voice. The alarm, its name, and what is happening are all spoken aloud.

#credits
Chalarmo is by ALS-softwhere.
Released under the MIT license; see the LICENSE file that ships alongside this readme.
Thanks for using chalarmo!
