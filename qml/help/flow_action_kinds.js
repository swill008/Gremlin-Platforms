// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Help chapter: the actions that branch, time or combine (Wait, Condition,
// Chain, Double Tap, Tempo, Smart Toggle, Hat as Buttons, Split Axis, Merge
// Axis, Dual Axis Deadzone, Axis Delta). Each has connection points on its box
// in the Binding Flow Editor (05 S191, 16 S48). The topic ids keep their
// "device-bindings-actions-" prefix so every link to them still works. Written
// to claude/plans/help-style-guide.md.

.pragma library

var chapter = { id: "flow-action-kinds", title: "Logic, timing and axis actions" }

function _how(items) {
    return "<h4>How to</h4><ol><li>" + items.join("</li><li>") + "</li></ol>"
}

function _see(items) {
    return "<h4>What you see</h4><ul><li>" + items.join("</li><li>") + "</li></ul>"
}

function _good(items) {
    return "<h4>Good to know</h4><ul><li>" + items.join("</li><li>") + "</li></ul>"
}

function _link(id, title) {
    return "<a href=\"topic:device-bindings-actions-" + id + "\">" + title + "</a>"
}

// The line every form of a branching action carries (05 S191).
var _points = "<a href=\"topic:binding-flow-editor-connections\">Connection points</a>"

function topics() {
    var actions = "Actions"
    return [
        {
            id: "device-bindings-actions-wait",
            section: actions,
            title: "Wait",
            body: "<p>Use Wait to pause for a moment before the next action runs, or to repeat a set of actions while you hold a button. It works on buttons and keys. Other bindings, timers and macros go on while a Wait box waits.</p>"
                + _how([
                    "Right-click a button or key and choose <b>Insert › Logic and Timing › Wait</b>.",
                    "Double-click the Wait box and set the wait time in milliseconds. The smallest time is 10 ms.",
                    "Connect the Wait box's point to the actions that should run after the wait.",
                    "To repeat, draw a connection from an action after the Wait box back to an earlier box, so the loop goes back through the Wait box. A box can't connect to itself."
                ])
                + _see([
                    "With no loop through it, Wait is a plain delay for what follows. Its <b>Repeat</b> setting is grayed out.",
                    "<b>Hold</b> goes round and round until you release the control that started the loop.",
                    "<b>Count</b> runs the loop that many times in all, then stops. <b>Toggle</b> goes on until you press the control again.",
                    "The box's caption shows the wait time and the repeat word, for example \"200 ms · Hold\"."
                ])
                + _good([
                    "A loop of connections is allowed only when every way round it passes a Wait box. See <a href=\"topic:binding-flow-editor-loops\">Loops and the Wait box</a>.",
                    "A round is once round the loop. Rounds of one held loop never add up to the limit of 8 sends that applies between Logical Device controls.",
                    "If a round doesn't get back to the Wait box, the loop ends. For example, a Condition in the loop that is false with nothing on its false point ends it.",
                    "A press that reaches a loop already running does what Macro does: <b>Hold</b> ignores it, <b>Toggle</b> stops the loop, and <b>Count</b> queues more rounds.",
                    "While the profile is paused, a loop already running goes on, a new press is dropped, and releasing the control still ends a <b>Hold</b> loop.",
                    "Stopping the profile ends every loop at once. A change of mode leaves loops running."
                ]),
            related: ["binding-flow-editor-loops", "device-bindings-actions-macro", "device-bindings-actions-condition",
                      "device-bindings-actions-choose-action"]
        },
        {
            id: "device-bindings-actions-split-axis",
            section: actions,
            title: "Split Axis",
            body: "<p>Use Split Axis to give the two halves of one axis different jobs, for example brake and throttle on one pedal axis. <b>Split axis at</b> sets where the lower or left part ends and the upper or right part begins. The program stretches each part to the full range, so each one works like a whole axis.</p>"
                + _see([
                    "The box has two connection points, <b>lower</b> and <b>upper</b>. Connect each one to the actions that half should run.",
                    "The settings hold only the split value. " + _points + " are connected on the chart."
                ]),
            related: ["device-bindings-actions-merge-axis", "device-bindings-actions-response-curve", "binding-flow-editor-connections"]
        },
        {
            id: "device-bindings-actions-merge-axis",
            section: actions,
            title: "Merge Axis",
            body: "<p>Use Merge Axis to combine two axes into one value, for example two pedals into one rudder. The actions connected to the box's point receive that value.</p>"
                + _how([
                    "Insert a <b>Merge Axis</b> on the first axis.",
                    "In the Binding Flow Editor, open the second axis and draw a connection from its control box into the same Merge Axis box.",
                    "Double-click the box and choose the <b>Merge operation</b> (see below). The settings keep only <b>First axis</b> and <b>Second axis</b>. To set each one, choose <b>Record Inputs</b>, then move the axis.",
                    "Connect the box's point to the actions that should get the merged value, and choose <b>OK</b>."
                ])
                + _see([
                    "<b>Average</b>, <b>Minimum</b>, <b>Maximum</b> and <b>Sum</b> combine the two values that way.",
                    "<b>Maximum Deflection</b> uses whichever axis is furthest from center. When both are equally far, the second axis wins.",
                    "<b>Bidirectional</b> and <b>Closest to Center</b> are also offered."
                ])
                + _good([
                    "A new Merge Axis is its own box. The settings have no pick list, no <b>+</b> button and no <b>Use This Axis</b>.",
                    "Two axes share one Merge Axis box by a second connection into it. See <a href=\"topic:binding-flow-editor-share-box\">Use one action from two places</a>.",
                    "If a stick that feeds it is unplugged while the profile is running, that axis reads as centered. The program then works out the merged value again."
                ]),
            related: ["device-bindings-actions-split-axis", "device-bindings-actions-dual-axis-deadzone", "binding-flow-editor-share-box"]
        },
        {
            id: "device-bindings-actions-dual-axis-deadzone",
            section: actions,
            title: "Dual Axis Deadzone",
            body: "<p>Use Dual Axis Deadzone to ignore small movements around the center of a pair of axes, such as a stick's X and Y. It has one round <b>Inner</b> deadzone and a square <b>Outer</b> limit.</p>"
                + _how([
                    "Insert a <b>Dual Axis Deadzone</b> on the first axis.",
                    "Open the second axis and draw a connection from its control box into the same box. The settings keep only <b>First axis</b> and <b>Second axis</b>. To set each one, choose <b>Record Inputs</b>, then move the axis.",
                    "Connect the box's two points, <b>first</b> and <b>second</b>, to the actions for each axis's result."
                ])
                + _good([
                    "A new Dual Axis Deadzone is its own box. The settings have no pick list, no <b>+</b> button and no <b>Use This Axis</b>.",
                    "Two axes share one box by a second connection into it. See <a href=\"topic:binding-flow-editor-share-box\">Use one action from two places</a>.",
                    "If a stick that feeds it is unplugged while the profile is running, that axis reads as centered. The program then works out the result again."
                ]),
            related: ["device-bindings-actions-response-curve", "device-bindings-actions-merge-axis", "binding-flow-editor-share-box"]
        },
        {
            id: "device-bindings-actions-axis-delta",
            section: actions,
            title: "Axis Delta",
            body: "<p>Use Axis Delta to turn axis movement into button presses, for example to step through a list with a dial. Each time the axis moves by the <b>Change threshold</b>, it presses and releases the actions on one point.</p>"
                + _see([
                    "The <b>positive</b> point runs its actions for the axis value going up.",
                    "The <b>negative</b> point runs its actions for the axis value going down.",
                    "Connect each point to its actions on the chart. The settings hold only the threshold."
                ])
                + _good([
                    "A new Axis Delta starts with the <b>Threshold</b> set in Options under <b>Axis Delta</b> <a href=\"show:option/Threshold\">Show me ›</a>."
                ]),
            related: ["device-bindings-actions-split-axis", "binding-flow-editor-connections"]
        },
        {
            id: "device-bindings-actions-condition",
            section: actions,
            title: "Condition",
            body: "<p>Use Condition to run some actions when something is true and others when it isn't, for example while a button is held. It can run when any one test is true, or only when all are.</p>"
                + _how([
                    "Double-click the Condition box and choose <b>Any</b> (one test is enough) or <b>All</b> (every test must be true).",
                    "Choose <b>Add Condition</b> and pick its kind: Joystick, Keyboard, Current Input, vJoy, Logical Device state or <b>current mode is …</b>.",
                    "Choose <b>OK</b>. Then connect the box's <b>true</b> point and its <b>false</b> point to the actions for each case."
                ])
                + _see([
                    "A stick button or key test can check <b>Pressed</b> or <b>Toggled on</b>. <b>Toggled on</b> turns on with one press and off with the next, while the profile runs.",
                    "New button and key tests start on <b>Pressed</b>.",
                    "A new vJoy test starts on the first selected vJoy output. If none is selected, it isn't added and a notice says why."
                ])
                + "<h4>The test of the mode</h4>"
                + "<p>The test <b>current mode is …</b> names one mode or several. It is true when the current mode is any of them.</p>"
                + _see([
                    "\"Current mode\" is the mode the program is in when the Condition runs, not the mode of the lane the binding is drawn in.",
                    "A mode that inherits Default doesn't count as Default. To cover both, list both modes.",
                    "A new mode test starts with the mode in the settings form's title already chosen. It stays on that mode when you change the mode on the status bar.",
                    "When the Condition holds only the mode test, its false point is labeled \"any other mode\"."
                ])
                + _good([
                    "If you rename a mode, every mode test that names it follows. If you delete a mode, it leaves the tests that name it.",
                    "A mode test with no mode left is unfinished. Saving asks first, and the running profile leaves the whole Condition out.",
                    "A test on an input that isn't selected in Module Setup sees it as not pressed or centered.",
                    "If a stick is unplugged, its tests count as false, so later presses run the actions for false. Nothing runs at the moment you unplug it, and OSC tests aren't affected.",
                    "When you release an input, the release goes to the same connection its press took, even if the condition changed while you held it. This includes the mode test.",
                    "Every button and key is toggled off each time the profile starts, and hat tests don't offer <b>Toggled on</b>.",
                    "<b>Toggled on</b> isn't the " + _link("smart-toggle", "Smart Toggle") + " action. They can disagree on the same button, because a long hold in Smart Toggle acts only while you hold it.",
                    "A false point with nothing connected ends that press there. The other connections that leave the same point still run."
                ]),
            related: ["device-bindings-actions-chain", "device-bindings-actions-tempo", "device-bindings-actions-smart-toggle",
                      "device-bindings-actions-wait", "device-bindings-actions-sensitivity-window"]
        },
        {
            id: "device-bindings-actions-chain",
            section: actions,
            title: "Chain",
            body: "<p>Use Chain to make one input do something different each time you press it. Each press runs the next step, in order.</p>"
                + _how([
                    "Double-click the Chain box and set <b>Steps</b>. Each step is one connection point of the box, numbered 1, 2 and so on.",
                    "Connect each step's point to the actions that step should run.",
                    "Set <b>Timeout (sec, 0 = never)</b>."
                ])
                + _good([
                    "If the timeout passes with no press, the chain starts again at the first step.",
                    "If you lower <b>Steps</b> and a step that goes has connections, the program asks first."
                ]),
            related: ["device-bindings-actions-double-tap", "device-bindings-actions-condition", "binding-flow-editor-connections"]
        },
        {
            id: "device-bindings-actions-double-tap",
            section: actions,
            title: "Double Tap",
            body: "<p>Use Double Tap to give a single tap and a double tap different actions. Two taps within <b>Double-tap threshold (sec)</b> count as a double tap.</p>"
                + _see([
                    "The box has two connection points, <b>single</b> and <b>double</b>. Connect each one to its actions on the chart.",
                    "With <b>exclusive</b>, a single tap waits to see whether a second tap comes, so only the single-tap or the double-tap actions run.",
                    "With <b>combined</b>, the single-tap actions run at once on every press, and a double tap also runs the double-tap actions."
                ])
                + _good([
                    "A new Double Tap starts with the <b>Duration</b> set in Options under <b>Double Tap</b> <a href=\"show:option/Double Tap duration\">Show me ›</a>.",
                    "A Double Tap can be fed by two controls. Their presses go through its one memory, mixed."
                ]),
            related: ["device-bindings-actions-tempo", "device-bindings-actions-chain", "binding-flow-editor-connections"]
        },
        {
            id: "device-bindings-actions-tempo",
            section: actions,
            title: "Tempo",
            body: "<p>Use Tempo to give a quick tap and a long hold different actions. A press longer than <b>Long-press threshold (sec)</b> counts as a long press. <b>Activate on</b> decides whether the actions run when you press or when you release.</p>"
                + _see([
                    "The box has two connection points, <b>short</b> and <b>long</b>. Connect each one to its actions on the chart.",
                    "The settings hold the threshold and <b>Activate on</b>. " + _points + " are connected on the chart."
                ])
                + _good([
                    "A new Tempo starts with the <b>Duration</b> set in Options under <b>Tempo</b> <a href=\"show:option/Tempo duration\">Show me ›</a>.",
                    "A Tempo can be fed by two controls. Their presses go through its one memory, mixed."
                ]),
            related: ["device-bindings-actions-double-tap", "device-bindings-actions-smart-toggle", "binding-flow-editor-connections"]
        },
        {
            id: "device-bindings-actions-smart-toggle",
            section: actions,
            title: "Smart Toggle",
            body: "<p>Use Smart Toggle when you want one input to work as either a toggle or a hold, depending on how long you press it. A quick press (let go within <b>Hold time (sec)</b>) turns its actions on until you press again. A longer hold keeps them on only while you hold it.</p>"
                + _see([
                    "The box has one connection point. Connect it to the actions that the toggle turns on."
                ])
                + _good([
                    "Two controls can feed one Smart Toggle. A press of either one flips the same toggle.",
                    "A Smart Toggle that's on stays on when you change mode. It ends with a quick press in its own mode, or when you stop the profile.",
                    "A new Smart Toggle starts with the <b>Duration</b> set in Options under <b>Smart Toggle</b> <a href=\"show:option/Smart Toggle duration\">Show me ›</a>."
                ]),
            related: ["device-bindings-actions-tempo", "binding-flow-editor-share-box"]
        },
        {
            id: "device-bindings-actions-hat-as-buttons",
            section: actions,
            title: "Hat as Buttons",
            body: "<p>Use Hat as Buttons to give each hat direction its own actions. With <b>Button mode</b> set to <b>4 way</b>, you get up, down, left and right. <b>8 way</b> adds the four diagonals.</p>"
                + _see([
                    "Each direction is one connection point on the box. Connect each one to its actions on the chart."
                ])
                + _good([
                    "If a diagonal has connections, switching from 8 way to 4 way asks you first. Choose <b>Switch to 4 way</b> to remove them."
                ]),
            related: ["device-bindings-actions-choose-action", "binding-flow-editor-connections"]
        }
    ]
}
