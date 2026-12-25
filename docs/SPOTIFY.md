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

1. Open [developer.spotify.com/dashboard](https://developer.spotify.com/dashboard) and sign in with your account.
2. Press **Create app**. The name and the description are up to you, for example “Cenzontle”.
3. In **Redirect URIs** paste the address shown in Cenzontle Live, in **Songs → Spotify**. Normally it is this one:

   ```
   http://127.0.0.1:8765/spotify
   ```

4. Press **Add**. The address has to appear in the list below.
5. Under the question about which API you will use, tick **Web API**.
6. Accept Spotify's terms and press **Save**.

## 2. Connect it

<img src="spotify.webp" width="400" alt="The Spotify part of Songs: the address, the Client ID and the button to connect">

1. In your Spotify app, open **Settings** and copy the **Client ID**. The “Client secret” is not needed: don't copy it.
2. In Cenzontle Live, open **Songs**, tick **Take requests** and paste it in **Paste its Client ID here**.
3. Read the terms, tick the box and press **Connect Spotify**.
4. Spotify opens. Press **Agree** and you are done.

To try it, play something in Spotify, type a song in **Songs** and add it.

## If something fails

| What you see | What to do |
|---|---|
| `redirect_uri: Not matching configuration` | The address is missing in your Spotify app or is not identical. `localhost`, `https` or a `/` at the end don't work. Check that you pressed **Add** and then **Save** |
| `INVALID_CLIENT` | The Client ID is incomplete or belongs to an app you deleted. Copy it again |
| It connects, but no song goes in | Spotify has to be open and playing on some device |
| Another account is the one playing | Add it in **User Management**, in your Spotify app |
| It stopped working after months | The permission lasts 6 months. Connect again |
| You opened Cenzontle Live with another port | The address changes with it: copy the new one from **Songs** and add it too |
| You host it on a server | Spotify requires HTTPS: open the panel through your domain and copy the address it shows |

## Taking the permission away

Press **Disconnect Spotify** in the app, or remove it at [spotify.com/account/apps](https://www.spotify.com/account/apps).
The permission is stored only on the computer that runs the app.
