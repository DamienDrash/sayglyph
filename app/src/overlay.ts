import { mount } from "svelte";
import "./app.css";
import Overlay from "./Overlay.svelte";

if (import.meta.env.MODE === "mock") {
  const { installMock } = await import("./mock/ipc");
  installMock("overlay");
}

const overlay = mount(Overlay, { target: document.getElementById("overlay")! });

export default overlay;
