# TinyCharge

hi c:, blob stops your laptop from charging past 80%, so the battery stays healthy for longer.

<img src=".github/screens.webp" width="840" alt="TinyCharge, a green blob with a plug on his head, three times: charging to 100%, charging but stopping at 80%, and asleep because the battery is holding at 80%">

> [!IMPORTANT]
> he is **only** for the gigabyte aero x16 1vh. on any other laptop he says no and changes nothing.

**[download TinyCharge](https://github.com/tinyblobs/TinyCharge/releases/latest)** for windows 11.

### how it works

1. get TinyCharge.zip from there, right-click it and pick "extract all". put the folder somewhere like documents.
2. open TinyCharge.exe. windows asks if you want to allow it. click yes.
3. click "stop charging at 80%".
4. right-click him next to the clock and tick "start with windows". can't see him? click the little ^ arrow down there.

that's the whole manual ;-;

going on a trip? click "turn off and charge to 100%".

getting rid of him? click that too, **before** you delete him, or the laptop may keep stopping at 80% without him.<br>
cold ;(

windows says it doesn't know him? true, i'm not a big company :P click "more info", then "run anyway". if you got him from some random site and not from here, don't.

the rest is in [START-HERE.txt](START-HERE.txt).

### for nerds

* 32.5 kb. rust without the standard library. no driver and no gigabyte software needed.
* the charge limit is the only thing he ever changes, and he reads it back every time to make sure.
* nothing runs while his window is closed. he only takes a look when he starts, when the laptop wakes up and when the power changes.
* [source/build.cmd](source/build.cmd) builds him. with rust 1.101.0 mine comes out the same again, byte for byte.

mit license. use it, change it, share it. just keep my name on it.

-dani
