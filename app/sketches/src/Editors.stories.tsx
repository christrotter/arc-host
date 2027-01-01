import type { Story } from '@ladle/react';

import { Colours } from './Colours.tsx';
import { Devices } from './Devices.tsx';
import { Metrics } from './Metrics.tsx';
import { Settings } from './Settings.tsx';
import { Trackball } from './Trackball.tsx';
import { Window } from './Window.tsx';

export default { title: 'Keyboard' };

const args = { isWide: true };
const argTypes = { isWide: { name: 'Editor fills the window', control: { type: 'boolean' as const } } };
const story = (props: Parameters<typeof Window>[0]) => {
  const one: Story<typeof args> = ({ isWide }) => <Window {...props} isWide={isWide} />;
  return Object.assign(one, { args, argTypes });
};

// Ladle reads the names from the text, so each is written out. A number stays with its sketch: 2 was a key's editor that the
// user didn't choose
export const Whole = story({});
Whole.storyName = '1 Whole keyboard: click a part';
export const Key = story({ start: 'R_R2_C5' });
Key.storyName = '3 Key';
export const Dpad = story({ start: 'R_DPAD_LEFT' });
Dpad.storyName = '4 Dpad';
export const Ring = story({ start: 'R_RING' });
Ring.storyName = '5 Ring encoder';
export const Wheel = story({ start: 'R_TOP_UPPER' });
Wheel.storyName = '6 Upper encoder';
export const Ball = story({ start: 'L_ball' });
Ball.storyName = '7 Left trackball';
export const Thumb = story({ start: 'L_THUMB_2' });
Thumb.storyName = '8 Thumb key';
export const Panel = story({ start: 'R_PANEL' });
Panel.storyName = '10 LED panel';
export const OfLayer = story({ start: 'R_LAYER' });
OfLayer.storyName = '11 Layer settings';
export const OfApp = story({ start: 'R_LAYER', on: 'Calculator' });
OfApp.storyName = '12 App layer settings';
export const New = story({ start: 'R_R3_C2' });
New.storyName = '13 Key with a New keycode button, no Keycodes tab';
export const OfDevices: Story = () => <Devices />;
OfDevices.storyName = '14 Devices';
export const OfDevelopers: Story = () => <Devices start="Developer" />;
OfDevelopers.storyName = '15 Developer';
export const OfTrackball: Story = () => <Trackball />;
OfTrackball.storyName = '16 Trackball';
export const OfMetrics: Story = () => <Metrics />;
OfMetrics.storyName = '17 Metrics';
export const OfSettings: Story = () => <Settings />;
OfSettings.storyName = '18 Settings';
export const Print: Story = () => <Colours />;
Print.storyName = '9 Print colours';
