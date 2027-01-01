package com.breezone.app.data

import kotlin.test.Test
import kotlin.test.assertEquals

class MenuTest {
    private val sections = listOf("climate", "energy", "lights", "module:ambiance/ambiance").map { it to it }

    private fun InstallationMenu.shown() = ordered(sections) { _, b -> b.name }.filterNot { hides(it.first) }.map { it.second }

    @Test
    fun withoutAMenuTheSectionsStayAsTheyAre() {
        assertEquals(sections.map { it.first }, InstallationMenu().shown())
    }

    @Test
    fun theMenuOrdersHidesAndAddsDashboards() {
        val menu = FzJson.decodeFromString(
            InstallationMenu.serializer(),
            """{"items": [{"id": "lights", "hidden": false}, {"id": "home_3d", "hidden": true},
                {"id": "board_1", "hidden": false, "board": {"name": "Soirée", "icon": "moon"}}, {"id": "climate", "hidden": true}], "can_edit": true}""",
        )
        assertEquals(listOf("lights", "module:ambiance/ambiance", "Soirée", "energy"), menu.shown())
        assertEquals(listOf(true, false, false), listOf("climate", "lights", null).map(menu::hides))
    }

    @Test
    fun the3dHomeIsHiddenUntilItIsTurnedOn() {
        assertEquals(true, InstallationMenu().hides("home_3d"))
        assertEquals(true, InstallationMenu(listOf(MenuItem("lights"))).hides("home_3d"))
        assertEquals(false, InstallationMenu(listOf(MenuItem("home_3d"))).hides("home_3d"))
    }

    @Test
    fun aPhoneChoosesItsPagesOverTheMenu() {
        val menu = InstallationMenu(listOf(MenuItem("lights"), MenuItem("climate", hidden = true)))
        val own = menu.choosing("lights", false).choosing("climate", true).choosing("home_3d", true)
        assertEquals(listOf(true, false, false), listOf("lights", "climate", "home_3d").map(own::hides))
        assertEquals(menu, own.choosing("lights", true).choosing("climate", false).choosing("home_3d", false), "back to the menu, which it follows again")
        assertEquals(sections.map { it.first }.toSet(), own.ordered(sections) { _, b -> b.name }.map { it.first }.toSet(), "those hidden are still listed")
    }

    @Test
    fun theSchedulesAreHiddenUntilChosenOnThePhone() {
        val menu = InstallationMenu(listOf(MenuItem("schedules")))
        assertEquals(listOf(true, true, false), listOf(InstallationMenu(), menu, menu.choosing("schedules", true)).map { it.hides("schedules") })
    }

    @Test
    fun aDashboardJustAddedGoesLast() {
        val menu = InstallationMenu(listOf(MenuItem("board_1", board = MenuBoard("Soirée", "moon"))))
        assertEquals(sections.map { it.first } + "Soirée", menu.shown())
    }

    @Test
    fun aDashboardOfOnesOwnIsToldFromThoseOfEveryone() {
        val menu = FzJson.decodeFromString(
            InstallationMenu.serializer(),
            """{"items": [{"id": "board_1", "hidden": false, "board": {"name": "Soirée", "icon": "moon"}},
                {"id": "board_2", "hidden": false, "board": {"name": "Mes plantes", "icon": "tree"}, "mine": true}], "can_edit": false}""",
        )
        assertEquals(listOf(null, MenuBoard("Mes plantes", "tree"), null), listOf("board_1", "board_2", "lights").map(menu::myBoard))
        assertEquals(sections.map { it.first } + listOf("Soirée", "Mes plantes"), menu.shown())
    }

    @Test
    fun aPhoneArrangesItsPagesOverTheMenu() {
        val usual = listOf("climate", "energy", "lights")
        val pages = usual.map { it to it }
        val own = InstallationMenu().arranging(listOf("lights", "climate", "energy"), usual)
        assertEquals(listOf("lights", "climate", "energy"), own.arranged(pages).map { it.first })
        assertEquals(listOf("lights", "climate", "solar"), own.arranged(listOf("climate", "solar", "lights").map { it to it }).map { it.first }, "one gone, one new")
        val without = own.arranging(listOf("energy", "climate"), listOf("climate", "energy"))
        assertEquals(listOf("lights", "energy", "climate"), without.arranged(pages).map { it.first }, "one missing meanwhile keeps its place")
        assertEquals(InstallationMenu(), own.arranging(usual, usual), "back to the menu, which it follows again")
    }
}
