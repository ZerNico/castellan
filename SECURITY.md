# Security policy

Only the latest release gets fixes.

Report a vulnerability through **Security, Report a vulnerability** on GitHub, not in a public issue. Say which version it is, how it runs, and how to see the problem. Leave out passwords, `secret.key` and screenshots with account names.

## What to know

- Whoever can log in controls the connected devices. Without a password the server only answers its own computer. With `CASTELLAN_BIND` open to others, a password has to be set.
- It connects to the game's servers and Hugging Face for its files, to GitHub once a day to look for a newer version, and to where you send alerts. Nothing else.
- It speaks plain HTTP. Use a VPN or a proxy with HTTPS outside your own network.
- Attack scripts run without files or network, and with a limit for memory and time. Still, read scripts of others before you use them.
- An emulator or phone with adb over the network can be controlled by everyone in it. Keep that port private, too.
