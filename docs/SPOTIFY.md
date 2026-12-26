# Connecting your Spotify

[Español](es/SPOTIFY.md)

So that the songs your viewers request go into your own queue. It takes about five minutes and is done only once. You
need **Spotify Premium**. Without Spotify, the Songs section works all the same, as a list you tick by hand.

> The app is only a remote control: it plays and streams nothing. Spotify is for personal use and gives no right to
> broadcast its music. **Listen on headphones and keep its sound out of your live.** See the [terms](../TERMS.md).

## Why you create an app of your own

Spotify asks every program for an identification, the “Client ID”. With one of your own, you depend on nobody's quota
and no server of ours sees what you listen to. It is not a password, but there is no need to share it.

## 1. Create it

Go to [developer.spotify.com/dashboard](https://developer.spotify.com/dashboard) with your usual account and press
**Create app** (1):

![The main page, with the Create app button marked](spotify-dashboard.webp)

Fill in the form:

<img src="spotify-create.webp" width="560" alt="The Create app form: name, description, Redirect URI, Add, the box of the terms and Save">

1. **App name:** any name you like, for example “Cenzontle Live”.
2. **App description:** any sentence. **Website** is left empty.
3. **Redirect URI:** paste the address shown in Cenzontle Live, in **Songs** › **Spotify**. It is normally this one:

   ```
   http://127.0.0.1:8765/spotify
   ```

4. Press **Add**. The address has to stay in the list.
5. Read Spotify's terms and, if you agree, tick the box.
6. Press **Save**. If it asks which API you will use, choose **Web API**.

## 2. Connect it

1. On the page that opens after saving, copy the **Client ID** with this button. The “Client secret” is not needed: don't copy it or
   show it to anybody.

![The page of your app in Spotify, with the button to copy the Client ID](spotify-id.webp)

<img src="spotify.webp" width="400" alt="The Spotify part of Songs: the address, the Client ID and the button to connect">

2. In Cenzontle Live, open **Songs**, tick **Take requests** and paste it in **Paste its Client ID here**.
3. Read the terms, tick the box and press **Connect Spotify**.
4. Spotify opens. Press **Agree** and you are done.

To try it, play something in Spotify, type a song in **Songs** and add it.

## Correct the address

If Spotify says `redirect_uri: Not matching configuration`, the address is missing or is not identical:

1. In the [Dashboard](https://developer.spotify.com/dashboard), open your app, go down to **App details** and press **Edit**.
2. In **Redirect URIs**, paste the one that the button in **Songs** copies, press **Add** and save.

![App details, with the Edit button and Redirect URIs marked](spotify-edit.webp)

## If something fails

| What you see | What to do |
|---|---|
| `redirect_uri: Not matching configuration` | The address is missing in your Spotify app or is not identical. `localhost`, `https` or a `/` at the end don't work. [Correct it like this](#correct-the-address) |
| `INVALID_CLIENT` | The Client ID is incomplete or belongs to an app you deleted. Copy it again |
| It connects, but no song goes in | Spotify has to be open and playing on some device |
| Another account is the one playing | Add it in **User Management**, in your Spotify app |
| It stopped working after months | The permission lasts 6 months. Connect again |
| You opened Cenzontle Live with another port | The address changes with it: copy the new one from **Songs** and add it too |
| You host it on a server | Spotify requires HTTPS: open the panel through your domain and copy the address it shows |

## Taking the permission away

Press **Disconnect Spotify** in the app, or remove it at [spotify.com/account/apps](https://www.spotify.com/account/apps).
The permission is stored only on the computer that runs the app.
