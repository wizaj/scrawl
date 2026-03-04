<script>
  let { visible = false, onclose } = $props();

  const isMac = navigator.platform.includes('Mac');
  const mod = isMac ? 'Cmd' : 'Ctrl';
</script>

<div class="shortcuts {visible ? 'visible' : ''}">
  <h3>Shortcuts</h3>

  <button type="button" title="Close shortcuts" onclick={onclose}>×</button>

  <ul>
    <li>
      <span><kbd>{mod}+up</kbd></span>
      <span>move current line up</span>
    </li>
    <li>
      <span><kbd>{mod}+down</kbd></span>
      <span>move current line down</span>
    </li>
    <li>
      <span><kbd>{mod}+d</kbd></span>
      <span>delete current line</span>
    </li>
    <li>
      <span><kbd>{mod}+w</kbd> / <kbd>{mod}+q</kbd></span>
      <span>close application</span>
    </li>
    <li>
      <span><kbd>{mod}+=/+</kbd></span>
      <span>zoom text in</span>
    </li>
    <li>
      <span><kbd>{mod}+-</kbd></span>
      <span>zoom text out</span>
    </li>
    <li>
      <span><kbd>{mod}+0</kbd></span>
      <span>reset text size</span>
    </li>
    <li>
      <span><kbd>{mod}+]/[/k</kbd></span>
      <span>fold / collapse block</span>
    </li>
    <li>
      <span><kbd>{mod}+f</kbd></span>
      <span>search (supports regular expressions)</span>
    </li>
    <li>
      <span><kbd>Shift+{mod}+f</kbd></span>
      <span>replace</span>
    </li>
    <li>
      <span><kbd>Shift+{mod}+r</kbd></span>
      <span>replace all</span>
    </li>
    <li>
      <span><kbd>{mod}+g</kbd></span>
      <span>
        go to line (supports line:col, +n/-n for relative)
      </span>
    </li>
    <li>
      <span><kbd>{mod}+/</kbd> or <kbd>{mod}+l</kbd></span>
      <span>add or toggle a checkbox</span>
    </li>
    <li>
      <span><kbd>F1</kbd></span>
      <span>show / hide this shortcuts overlay</span>
    </li>
    <li>
      <span><kbd>F11</kbd></span>
      <span>toggle fullscreen</span>
    </li>
    <li>
      <span><kbd>{mod}+i</kbd></span>
      <span>toggle between light and dark theme</span>
    </li>
    <li>
      <span><kbd>{mod}+s</kbd></span>
      <span>…this does nothing. (autosaves already)</span>
    </li>
  </ul>
</div>
