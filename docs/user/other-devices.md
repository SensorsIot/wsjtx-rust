# Other devices: a second PC or a phone

The program can show its page on another PC, a tablet or a phone. The radio stays at the shack's PC; the other
device only shows the page and gives your commands.

> **Warning: the program asks for no password. Whoever reaches its page can work your station and transmit
> with your callsign.** Use it in your home network or through a WireGuard tunnel only. Never open a port in your
> router for it. In a network that guests use, leave it off.

You do these steps once, in this order. The examples use the address `192.0.2.10` and the port `8443`: put the
address of your shack's PC in its place everywhere.

## 1. Choose the address

All devices use one and the same address, also the shack's PC itself.

- **At home:** the address of the shack's PC in your network. Type `ipconfig` in a PowerShell window and look for
  "IPv4 Address". Let your router always give this PC the same address.
- **Also from outside, with WireGuard on your router:** the same address. The tunnel must lead into your home
  network.
- **From outside, with WireGuard on the shack's PC itself:** the address this PC has in the tunnel. Then every
  device needs the tunnel, also at home.

## 2. Make the certificate

A browser needs a certificate to trust the page. The free tool [mkcert](https://github.com/FiloSottile/mkcert) makes
one on your own PC, and a *root* that tells your devices to trust it.

1. Press **Stop server** on the page of the program. If you have not done so yet,
   [back up your settings](installing.md#back-up-your-settings-and-logs).
2. On the shack's PC, open a PowerShell window and install mkcert:

   ```
   winget install FiloSottile.mkcert
   ```

3. Close the window, open a new one, and make the root. Windows asks whether to trust it: answer **Yes**.

   ```
   mkcert -install
   ```

4. Make the certificate in the data folder of the program, with your address at the end:

   ```
   cd $env:LOCALAPPDATA\wsjt-rust
   mkcert -cert-file server.pem -key-file server.key.pem 192.0.2.10
   ```

The program finds the two files by these names when you start it from the Start menu. mkcert says when the
certificate ends, after a little more than two years. Then, or when the address changes, stop the program, do
step 4 again and start it. The devices keep the root.

## 3. Give the program the address

The page shows the address under **Settings**, **Files**, **Operator link**, but you change it in a file:

1. The program must be stopped.
2. Open the [data folder](installing.md#what-is-on-the-pc), or the settings directory if you named one.
3. Copy `shack_settings.json`, so that you can go back.
4. Open `shack_settings.json` in Notepad and search for `"web_bind"`. Replace

   ```
   "web_bind":"127.0.0.1:8080"
   ```

   by this, with your address in the second part:

   ```
   "web_bind":"0.0.0.0:8443","web_origin":"https://192.0.2.10:8443"
   ```

   If the file has a `"web_origin"` already, change that one and add no second.
5. Save the file and start the program from the Start menu.

`web_bind` says where the program listens: `0.0.0.0` means every network of this PC. `web_origin` is the address
that you type in the browser. It must begin with `https://` and be the address in the certificate. The window
on the shack's PC now opens at this address too.

## 4. Open the firewall

Windows keeps other devices away until you allow them. Open a PowerShell window **as administrator** and run:

```
New-NetFirewallRule -DisplayName "wsjt-rust" -Direction Inbound -Action Allow -Profile Private -Program "$env:LOCALAPPDATA\Programs\wsjt-rust\wsjt-rust.exe"
```

This rule holds only in networks that Windows calls *private*. See what yours is called:

```
Get-NetConnectionProfile
```

- If your home network is `Public`, change it in the Windows settings: **Network & internet**, your connection,
  **Private network**.
- **With WireGuard on the shack's PC,** the tunnel is `Public`, so the rule does not hold there. While the
  tunnel is on, add a rule for the tunnel alone, with its name as WireGuard shows it:

  ```
  New-NetFirewallRule -DisplayName "wsjt-rust WireGuard" -Direction Inbound -Action Allow -InterfaceAlias "NAME OF THE TUNNEL" -Program "$env:LOCALAPPDATA\Programs\wsjt-rust\wsjt-rust.exe"
  ```

If Windows itself asks whether wsjt-rust may use the network, allow private networks only.

## 5. Let each device trust the root

`mkcert -CAROOT` shows the folder of the root. It holds two files:

- `rootCA.pem` goes to your devices. Copy it, name the copy `wsjt-rust-root.crt`, and bring it to each device,
  for example by USB stick or by mail to yourself.
- `rootCA-key.pem` is **secret and never leaves this PC**. Whoever has it can make your devices trust any web
  site he forges.

**Windows PC:** double-click the file, press **Install Certificate**, choose **Current User**, then **Place all
certificates in the following store**, **Browse**, **Trusted Root Certification Authorities**. Finish, and answer
**Yes**. Then restart the browser.

**Android:** open the settings and search for "CA certificate"; it stands under security, encryption and credentials,
install a certificate. Read the warning, choose **Install anyway** and pick the file. The phone needs a screen lock.

**iPhone:** both parts are needed.

1. Open the file, from a mail or in the app Files. In **Settings**, tap **Profile Downloaded** and **Install**.
2. In **Settings**, **General**, **About**, **Certificate Trust Settings**, switch the root on.

## 6. Open the page and install it as an app

Open `https://192.0.2.10:8443` in the browser of the device. The page appears without a warning about the
certificate. Then it can have its own icon and window:

| Device | Steps |
| --- | --- |
| Windows, Edge | Menu **…**, **More tools**, **Apps**, **Install this site as an app** |
| Windows, Chrome | Menu **⋮**, **Cast, save, and share**, **Install page as app** |
| Android, Chrome | Menu **⋮**, **Add to Home screen**, **Install** |
| iPhone, Safari | **Share**, **Add to Home Screen** |

The app shows the same station as the window on the shack's PC. Closing it does not stop the program, and
**Stop server** stops it for all.

## If a device does not reach the page

| What you see | What to look at |
| --- | --- |
| The page does not load | Is the program running? Is the device in the home network or in the tunnel? Then the firewall, step 4. |
| A warning about the certificate | The root on this device, step 5, or another address than the one in the certificate, step 2. |
| The page opens, but without its values | The address in the browser is not exactly the one in `web_origin`, step 3. |

## If the program does not start any more

The message "Page not served" names the cause:

| Cause | What to do |
| --- | --- |
| another program uses the address | Take another port in `web_bind` and `web_origin`, for example 8444 in both. |
| the address or a TLS file cannot be used | Look at `web_bind`, and make the two certificate files again, step 2. |
| address, origin and TLS files do not fit together | Both files `server.pem` and `server.key.pem` must be there, and `web_origin` must begin with `https://`. |

**To go back to this PC alone,** stop the program, move `server.pem` and `server.key.pem` out of the data folder, and
change the line in `shack_settings.json` back to `"web_bind":"127.0.0.1:8080"` without a `web_origin`. As long as the
two files are there, the program starts only with an `https://` address.
