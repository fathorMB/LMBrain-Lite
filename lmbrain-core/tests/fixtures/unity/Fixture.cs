using UnityEngine;
using UnityEditor;
using System;
public class Component : MonoBehaviour {
    void Awake() {}
    void OnValidate() {}
    void OnAudioFilterRead(float[] data, int channels) {}
    [RuntimeInitializeOnLoadMethod] static void Initialize() {}
    [MenuItem("Tools/Run")] static void Menu() {}
    void Callback() {}
    void Setup() { Action action = Callback; action(); }
    void Unused() {}
}
class Ordinary { void Awake() {} }
