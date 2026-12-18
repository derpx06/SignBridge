package com.whispr.app.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Width classes (Material window size classes): phone portrait, small tablet or phone landscape, large tablet or desktop window. */
enum class WindowSize { Compact, Medium, Expanded }

val LocalSize = compositionLocalOf { WindowSize.Compact }

fun sizeFor(width: Dp) = when {
    width >= 840.dp -> WindowSize.Expanded
    width >= 600.dp -> WindowSize.Medium
    else -> WindowSize.Compact
}

/** A screen's content, centred and never wider than [max], so lines stay readable on a tablet. */
@Composable
fun Page(max: Dp = 720.dp, content: @Composable BoxScope.() -> Unit) =
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) { Box(Modifier.widthIn(max = max).fillMaxSize(), content = content) }
