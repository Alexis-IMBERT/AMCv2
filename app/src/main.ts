import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { watchWindow } from "./lib/feedback";

watchWindow();

const target = document.getElementById("app");
if (!target) throw new Error("no #app element");
export default mount(App, { target });
