# Pi-Home Dashboard

[Pi-Home Dashboard](https://github.com/msmouni/pi-home-dashboard) is the web application for the [Pi-Home](https://github.com/msmouni/pi-home-os) system, built with Rust and [Axum](https://github.com/tokio-rs/axum).

It provides user authentication and a web interface for monitoring sensor data and controlling connected devices.

<p align="center">
  <img src="docs/dashboard.gif" alt="Sensor charts, Zigbee devices and camera in the dashboard" width="800">
</p>

Sensors and devices are handled by [pi-home-hub](https://github.com/msmouni/pi-home-hub), to which the dashboard is connected through a UNIX socket (`/run/pi-home/hub.sock`, or the one in the `PI_HOME_HUB_SOCKET` environment variable):

* **Zigbee devices** are connected through [Zigbee2MQTT](https://www.zigbee2mqtt.io/) and a Zigbee dongle.
* **MCU-based devices**, such as those running [sensors-node](https://github.com/msmouni/sensors-node), communicate through MQTT over Wi-Fi.

Both sensor information and device commands are exposed through the web interface, allowing users to monitor their environment and control connected devices from a browser.

## Camera

The Camera tab shows the video of an IP camera (RTSP, H.264 or H.265) and moves it (ONVIF PTZ). It was designed for an IMOU Ranger 2C.

The video can be paused or stopped, which also stops decoding it when nobody else is watching. The main stream has the best quality, the sub stream is much lighter to decode. This choice applies to everyone watching, and is reset to `CAMERA_RTSP_SUBTYPE` when the dashboard restarts.

Copy [camera.env.example](camera.env.example) to `/etc/pi-home-dashboard/camera.env` (or to `.env` when running locally), set the address and password of the camera, then restart the dashboard.

`gst-launch-1.0` must be installed, with the `rtspsrc`, `decodebin`, `videoconvert` and `jpegenc` elements, and the depayloader, parser and decoder of the codec (`rtph265depay`, `h265parse` and `avdec_h265`, or their H.264 equivalents). On Debian/Ubuntu:

```sh
sudo apt install gstreamer1.0-tools gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav
```

With Buildroot, in addition to `gst1-plugins-good`, `gst1-plugins-bad` and `gst1-libav`:

```
BR2_PACKAGE_GST1_PLUGINS_GOOD_JPEG=y
BR2_PACKAGE_GST1_PLUGINS_GOOD_PLUGIN_RTP=y
BR2_PACKAGE_GST1_PLUGINS_GOOD_PLUGIN_RTPMANAGER=y
BR2_PACKAGE_GST1_PLUGINS_GOOD_PLUGIN_RTSP=y
BR2_PACKAGE_GST1_PLUGINS_GOOD_PLUGIN_UDP=y
BR2_PACKAGE_GST1_PLUGINS_BAD_PLUGIN_VIDEOPARSERS=y
```

Moving the camera also needs the system's CA certificates (`BR2_PACKAGE_CA_CERTIFICATES=y`), even though it uses plain HTTP: without them, the ONVIF library panics and the dashboard shows "Failed to move the camera".
